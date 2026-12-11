"""Collect read-only evidence for the December 8 default network remediation."""
import concurrent.futures
import json
import subprocess
import sys
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import urlencode
from inventory_urls import inventory_destination, asset_service, open_inventory

project = "greentic-demos"
compute = f"https://compute.googleapis.com/compute/v1/projects/{project}"
token = subprocess.check_output(["gcloud", "auth", "print-access-token", "--quiet"], text=True, timeout=90).strip()


def read(url):
    destination = inventory_destination(url)
    try:
        headers = {"Authorization":"Bearer "+token}
        if destination.hostname == "cloudresourcemanager.googleapis.com":
            headers["X-Goog-User-Project"] = project
        with open_inventory(url, headers) as response:
            return json.load(response)
    except HTTPError as error:
        try:
            info = json.load(error)["error"]
        except (ValueError, KeyError):
            raise RuntimeError(f"HTTP {error.code}") from None
        reasons = [d["reason"] for d in info.get("details", []) if "reason" in d]
        raise RuntimeError(f"HTTP {error.code} {info.get('status', '')} {reasons}") from None


def pages(url, field):
    rows = []
    original = url
    while True:
        data = read(url)
        if data.get("unreachable"):
            raise ValueError("unreachable locations")
        items = data.get("items" if field.startswith("agg:") else field, [])
        if field.startswith("agg:"):
            for group in items.values():
                warning = group.get("warning", {}).get("code")
                if warning and warning != "NO_RESULTS_ON_PAGE":
                    raise ValueError(warning)
                rows.extend(group.get(field[4:], []))
        else:
            rows.extend(items)
        if not data.get("nextPageToken"):
            return rows
        url = original + ("&" if "?" in original else "?") + urlencode({"pageToken":data["nextPageToken"]})


project_data=read(compute)
number = read(f"https://cloudresourcemanager.googleapis.com/v1/projects/{project}")["projectNumber"]
net = read(compute + "/global/networks/default")
subnets = set(net["subnetworks"])
report = {"sharedVpcHostStatus":project_data.get("xpnProjectStatus","UNSPECIFIED"),"network": {k:net.get(k) for k in ("name","id","creationTimestamp","description","autoCreateSubnetworks","routingConfig","peerings","selfLink","firewallPolicy")}}
checks = {}
for kind in ("instances","instanceGroups","instanceGroupManagers","forwardingRules","routers","vpnGateways","targetVpnGateways","vpnTunnels","addresses","networkEndpointGroups","interconnectAttachments","backendServices","serviceAttachments","networkAttachments","subnetworks"):
    checks[kind] = (compute + "/aggregated/" + kind, "agg:"+kind)
for kind in ("firewalls","routes","addresses","forwardingRules","instanceTemplates"):
    checks["global/"+kind] = (compute + "/global/" + kind, "items")
checks.update({
    "cloud-sql":(f"https://sqladmin.googleapis.com/sql/v1beta4/projects/{project}/instances","items"),
    "private-service-access":("https://servicenetworking.googleapis.com/v1/services/servicenetworking.googleapis.com/connections?"+urlencode({"network":f"projects/{number}/global/networks/default"}),"connections"),
    "assets":(f"https://cloudasset.googleapis.com/v1/projects/{project}/assets?contentType=RESOURCE","assets"),
    "connectors":(f"https://vpcaccess.googleapis.com/v1/projects/{project}/locations/-/connectors","connectors"),
})
location_ids = subprocess.check_output(["gcloud","run","regions","list","--platform=managed","--project",project,"--format=value(locationId)","--quiet"], text=True, timeout=120).split()
if not location_ids:
    raise RuntimeError("Cloud Run region discovery returned no regions")
locations = [{"name": f"projects/{project}/locations/{region}", "locationId":region} for region in location_ids]
for location in locations:
    for kind in ("services","jobs","workerPools"):
        checks[location["locationId"]+"/"+kind]=(f"https://run.googleapis.com/v2/{location['name']}/{kind}",kind)


def refers(obj):
    if isinstance(obj, str):
        if obj.startswith(("[", "{")):
            try:
                return refers(json.loads(obj))
            except ValueError:
                pass
        return obj == "default" or obj.endswith("/networks/default") or obj in subnets or obj.endswith("/subnetworks/default")
    if isinstance(obj, list):
        return any(refers(v) for v in obj)
    return isinstance(obj, dict) and any(refers(v) for v in obj.values())


def scan(item):
    kind,(url,field)=item
    try:
        rows=pages(url,field)
        found=[r for r in rows if refers(r)]
        if kind in ("subnetworks","global/firewalls","global/routes"):
            keys=("id","name","description","creationTimestamp","network","region","ipCidrRange","purpose","role","secondaryIpRanges","direction","priority","sourceRanges","allowed","denied","disabled","targetTags","targetServiceAccounts","destRange","nextHopGateway","nextHopNetwork","routeType","tags")
            matches=[{k:r[k] for k in keys if k in r} for r in found]
        else:
            matches=[r.get("name",r.get("id","unnamed")) for r in found]
        result=dict(count=len(rows),references=matches)
        if kind=="assets":
            from collections import Counter
            result["types"]=dict(Counter(r["assetType"] for r in rows))
            result["read_times"]=sorted({r.get("updateTime","") for r in found})
        if kind == "assets":
            run = [r for r in rows if asset_service(r["assetType"]) == "run.googleapis.com"]
            result["run_vpc_settings_present"] = sum(any(marker in json.dumps(r).lower() for marker in ("vpcaccess", "vpc-access-connector", "network-interfaces")) for r in run)
        return kind,result
    except Exception as error:
        return kind,dict(incomplete=str(error))


with concurrent.futures.ThreadPoolExecutor(max_workers=10) as pool:
    report["inventory"]=dict(pool.map(scan,checks.items()))
Path(sys.argv[1]).write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
