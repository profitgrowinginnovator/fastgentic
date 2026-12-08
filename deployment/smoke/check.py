"""One private Cloud Run smoke invocation. Cloud IAM supplies the job's identity."""
import base64
import http.client
import json
import os
import re
from urllib.parse import urlencode, urlsplit

def exchange(host, path, headers, tls=True, body=None):
    conn = (http.client.HTTPSConnection if tls else http.client.HTTPConnection)(host, timeout=180 if body else 15)
    try:
        conn.request("POST" if body is not None else "GET", path, body=body, headers=headers)
        response = conn.getresponse()
        data = response.read(65537)
        if response.status != 200 or len(data) > 65536:
            raise RuntimeError(f"private smoke request rejected ({response.status})")
        return data
    finally:
        conn.close()

def verify():
    payload = json.loads(base64.urlsafe_b64decode(os.environ["FASTGENTIC_SMOKE"]))
    metadata = "metadata.google.internal"
    path = "/computeMetadata/v1/instance/service-accounts/default/"
    headers = {"Metadata-Flavor":"Google"}
    access = json.loads(exchange(metadata,path+"token",headers,False))["access_token"]
    service = os.environ["FASTGENTIC_SERVICE_RESOURCE"]
    if not re.fullmatch(r"projects/[a-z0-9-]+/locations/[a-z0-9-]+/services/[a-z0-9-]+", service):
        raise ValueError("invalid operator service binding")
    live = json.loads(exchange("run.googleapis.com","/v2/"+service,{"Authorization":"Bearer "+access}))
    allowed = {live["uri"], *live.get("urls",[]), *(t.get("uri") for t in live.get("trafficStatuses",[]))}
    url, audience = payload["url"], payload["audience"]
    target = urlsplit(url)
    if (url not in allowed or audience not in {live["uri"], *live.get("urls",[])}
            or target.scheme != "https" or not re.fullmatch(r"[a-z0-9.-]+\.run\.app", target.netloc)
            or target.path or target.query or target.fragment):
        raise ValueError("endpoint differs from operator-bound private service")
    token = exchange(metadata,path+"identity?"+urlencode({"audience":audience}),headers,False).decode()
    smoke = payload["smoke"]
    if not re.fullmatch(r"[a-zA-Z0-9_.-]+", smoke["capability"]):
        raise ValueError("invalid public capability")
    result = json.loads(exchange(target.netloc, "/invoke/"+smoke["capability"],
                                 {"Authorization":"Bearer "+token,"Content-Type":"application/json"},
                                 body=json.dumps(smoke["input"]).encode()))
    if result.get("status")!="completed" or json.loads(result["output_json"])!=smoke["expected"]:
        raise RuntimeError("signed capability returned an unexpected result")
    print("Private invocation verified", smoke["capability"], result["execution"])

if __name__ == "__main__":
    verify()
