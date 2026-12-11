# Test peer only. This image never enters the distribution.
FROM docker.io/library/debian@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
RUN apt-get update && apt-get install -y --no-install-recommends python3 postgresql && rm -rf /var/lib/apt/lists/*
COPY peer.py /peer.py
COPY start.sh /start.sh
ENTRYPOINT ["/bin/sh","/start.sh"]
