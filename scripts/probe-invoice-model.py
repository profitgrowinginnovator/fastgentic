"""Qualify the pinned offline model on synthetic invoice decisions over loopback."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time
from urllib.request import ProxyHandler, build_opener, Request

ROOT = Path(__file__).resolve().parents[1]
MODEL = "llama3.2:1b"
MANIFEST = Path("manifests/registry.ollama.ai/library/llama3.2/1b")
DIGEST = "baf6a787fdffd633537aa2eb51cfd54cb93ff08e28040095462bb63daf552878"
OUT = ROOT / "target/pr-07"
OPENER = build_opener(ProxyHandler({}))


def isolate_cache(dest, manifest_path=MANIFEST, digest=DIGEST, source=None):
    source = source or Path(os.environ.get("OLLAMA_MODELS", Path.home() / ".ollama/models"))
    data = (source / manifest_path).read_bytes()
    assert hashlib.sha256(data).hexdigest() == digest
    (dest / manifest_path.parent).mkdir(parents=True)
    (dest / manifest_path).write_bytes(data)
    (dest / "blobs").mkdir(exist_ok=True)
    manifest = json.loads(data)
    for entry in [manifest["config"], *manifest["layers"]]:
        sha = entry["digest"].removeprefix("sha256:")
        path = Path("blobs") / ("sha256-" + sha)
        shutil.copyfile(source / path, dest / path)
        with (dest / path).open("rb") as file:
            assert hashlib.file_digest(file, "sha256").hexdigest() == sha


def evaluate(endpoint):
    schema = dict(type="object", properties={"decision": {"enum": ["clear", "review"]}},
                  required=["decision"], additionalProperties=False)
    results = []
    for item in json.loads((ROOT / "examples/invoice/knowledge/evaluation.json").read_bytes()):
        facts = {k: item[k] for k in ("amount", "duplicate")}
        payload = dict(model=MODEL, stream=False, format=schema,
                       system="Review duplicate invoices or amounts of 5000 or more. Clear other invoices. Return the decision as JSON.",
                       prompt=json.dumps(facts), options=dict(seed=7, temperature=0, num_predict=40, num_ctx=1024))
        req = Request(endpoint + "/api/generate", json.dumps(payload).encode(),
                      {"Content-Type": "application/json"})
        with OPENER.open(req, timeout=60) as response:
            result = json.load(response)
        assert result["done"] and result["model"] == MODEL
        decoded = json.loads(result["response"])
        assert set(decoded) == {"decision"} and decoded["decision"] in ("review", "clear")
        results.append(dict(**item, actual=decoded["decision"], input_tokens=result["prompt_eval_count"],
                            output_tokens=result["eval_count"], milliseconds=result["total_duration"]/1e6))
    return results


def main(expanded_model=None, retrieval=False, hybrid=False, candidate=False):
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUT) as work:
        cache = Path(work) / "models"
        digest = DIGEST
        if expanded_model == "all-minilm:22m":
            if not retrieval:
                raise ValueError("all-minilm is an embedding model")
            digest="1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef"
            isolate_cache(cache, Path("manifests/registry.ollama.ai/library/all-minilm/22m"), digest,
                          OUT/"embedding-models")
        elif expanded_model == "llama3:8b":
            digest="365c0bd3c000a25d28ddbf732fe1c6add414de7275464c4e4d1c3b5fcb5d8ad1"
            isolate_cache(cache,Path("manifests/registry.ollama.ai/library/llama3/8b"),digest)
        elif expanded_model == "gemma3:latest":
            digest="a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a"
            isolate_cache(cache,Path("manifests/registry.ollama.ai/library/gemma3/latest"),digest)
        else:
            isolate_cache(cache)
        if hybrid:
            if expanded_model != "gemma3:latest" or retrieval:
                raise ValueError("--hybrid requires the qualified Gemma generation model")
            embed_digest="1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef"
            isolate_cache(cache, Path("manifests/registry.ollama.ai/library/all-minilm/22m"),
                          embed_digest, OUT/"embedding-models")
        with socket.socket() as port:
            port.bind(("127.0.0.1", 0))
            addr = "127.0.0.1:" + str(port.getsockname()[1])
        endpoint = "http://" + addr
        env = dict(os.environ, OLLAMA_HOST=addr, OLLAMA_MODELS=str(cache),
                   OLLAMA_NO_CLOUD="1", OLLAMA_NOPRUNE="1", OLLAMA_NUM_PARALLEL="1")
        with (OUT / "model-server.log").open("w") as log:
            proc = subprocess.Popen(["ollama", "serve"], env=env, stdout=log, stderr=subprocess.STDOUT)
            try:
                for _ in range(120):
                    if proc.poll() is not None:
                        raise RuntimeError("Ollama exited; inspect target/pr-07/model-server.log")
                    try:
                        with OPENER.open(endpoint + "/api/version", timeout=1) as response:
                            version = json.load(response)["version"]
                        break
                    except OSError:
                        time.sleep(.25)
                else:
                    raise TimeoutError("local Ollama startup")
                if candidate:
                    from invoice_eval import compare_generation
                    compare_generation(ROOT, OUT, OPENER, endpoint, expanded_model, digest, version)
                    return
                if hybrid:
                    from invoice_eval import evaluate_model, evaluate_retrieval
                    ranking = evaluate_retrieval(ROOT, OUT, OPENER, endpoint, "all-minilm:22m", embed_digest)
                    evaluate_model(ROOT, OUT, OPENER, endpoint, expanded_model, digest, version, ranking)
                    return
                if retrieval:
                    from invoice_eval import evaluate_retrieval
                    evaluate_retrieval(ROOT, OUT, OPENER, endpoint, expanded_model or MODEL, digest)
                    return
                if expanded_model:
                    from invoice_eval import evaluate_model
                    evaluate_model(ROOT, OUT, OPENER, endpoint, expanded_model, digest, version)
                    return
                rows = evaluate(endpoint)
                report = dict(model=MODEL, manifest_sha256=DIGEST, ollama_version=version,
                              correct=sum(r["actual"] == r["expected"] for r in rows), cases=rows)
                (OUT / "model-baseline.json").write_text(json.dumps(report, indent=2) + "\n")
                print(json.dumps(report))
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)


if __name__ == "__main__":
    import argparse
    parser=argparse.ArgumentParser()
    parser.add_argument("--expanded-model",choices=[MODEL,"gemma3:latest","all-minilm:22m","llama3:8b"])
    parser.add_argument("--retrieval",action="store_true")
    parser.add_argument("--hybrid",action="store_true")
    parser.add_argument("--candidate",action="store_true",help="replay the signed evaluation context with a candidate generator")
    args=parser.parse_args()
    if args.candidate and (args.expanded_model not in ("gemma3:latest","llama3:8b") or args.hybrid or args.retrieval):
        parser.error("--candidate requires a generation model without other evaluation modes")
    main(args.expanded_model,args.retrieval,args.hybrid,args.candidate)
