#!/usr/bin/env python3
"""Offline loopback TLS fixture and bounded automated host assertions."""
import json
import os
from pathlib import Path
import socketserver
import ssl
import subprocess
import sys
import threading

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'spikes/p3/target/evidence'
OUT.mkdir(parents=True, exist_ok=True)
TLS = OUT / 'tls'
TLS.mkdir(mode=0o700, exist_ok=True)


def openssl(*args):
    result = subprocess.run(['openssl', *args], cwd=TLS, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, check=False, timeout=30)
    with (OUT / 'tls-generation.log').open('ab') as log:
        log.write(result.stdout)
    if result.returncode:
        raise RuntimeError(result.stdout.decode())


(TLS / 'server.ext').write_text('basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost\n')
openssl('req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', 'ca.key',
        '-out', 'ca.pem', '-days', '2', '-subj', '/CN=Fastgentic synthetic test CA')
openssl('req', '-newkey', 'rsa:2048', '-nodes', '-keyout', 'server.key',
        '-out', 'server.csr', '-subj', '/CN=localhost')
openssl('x509', '-req', '-in', 'server.csr', '-CA', 'ca.pem', '-CAkey', 'ca.key',
        '-CAcreateserial', '-out', 'server.pem', '-days', '1', '-extfile', 'server.ext')
openssl('x509', '-in', 'ca.pem', '-outform', 'DER', '-out', 'ca.der')
for key in TLS.glob('*.key'):
    key.chmod(0o600)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.minimum_version = ssl.TLSVersion.TLSv1_2
context.load_cert_chain(TLS / 'server.pem', TLS / 'server.key')


class Handler(socketserver.BaseRequestHandler):
    def handle(self):
        self.request.settimeout(3)
        try:
            with context.wrap_socket(self.request, server_side=True) as stream:
                data = b''
                while b'\r\n\r\n' not in data and len(data) < 4096:
                    chunk = stream.recv(1024)
                    if not chunk:
                        return
                    data += chunk
                if not data.startswith(b'GET / HTTP/1.1\r\n'):
                    raise AssertionError(data)
                stream.sendall(b'HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok')
        except (ssl.SSLError, OSError):
            # Expected for unknown-CA/hostname-negative handshakes and disconnects.
            pass


with socketserver.ThreadingTCPServer(('127.0.0.1', 0), Handler) as server:
    server.daemon_threads = True
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    command = ['/usr/bin/time', '-l', str(ROOT / ('target/release' if os.environ.get('P3_PROBE_PROFILE')=='release' else 'spikes/p3/target/debug') / 'p3-feasibility-host'),
               sys.argv[1], str(ROOT / 'spikes/p3/target/fixtures'), str(server.server_address[1]), str(TLS / 'ca.der')]
    try:
        result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, timeout=60, check=False)
        (OUT / 'runtime.log').write_bytes(result.stdout)
        print(result.stdout.decode(), end='')
        code = result.returncode
    finally:
        server.shutdown()
        thread.join(timeout=5)
        # Test private keys are ephemeral and never part of retained evidence.
        for key in TLS.glob('*.key'):
            key.unlink()
sys.exit(code)
