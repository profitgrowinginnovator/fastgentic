"""Arm or remove the qualification's Cloud Scheduler backstop for one Cloud SQL instance."""
import argparse
import datetime as dt
import json
import re
import subprocess
from pathlib import Path

PROJECT = "greentic-demos"
REGION = "europe-west2"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("action", choices=("plan","arm","disarm"))
parser.add_argument("--name", required=True)
parser.add_argument("--deadline", required=True, help="UTC ISO timestamp including Z")
parser.add_argument("--receipt", required=True, type=Path)
args = parser.parse_args()
if not re.fullmatch(r"fg13-[a-z0-9]{6,12}", args.name) or not args.deadline.endswith("Z"):
    raise SystemExit("expected a unique fg13 name and UTC deadline")
name = args.name
deadline = dt.datetime.fromisoformat(args.deadline.replace("Z","+00:00"))
fire = (deadline - dt.timedelta(minutes=25)).replace(second=0, microsecond=0)
role = name.replace("-","")+"SqlExpiry"
account = name+"-expiry"
mail = account+"@"+PROJECT+".iam.gserviceaccount.com"
db = name+"-pg"
job = name+"-expire-sql"
condition = {"title":name+"-sql-expiry", "expression":(
    f"resource.type == 'sqladmin.googleapis.com/Instance' && resource.name == 'projects/{PROJECT}/instances/{db}'"
    f" && request.time < timestamp('{args.deadline}')")}
spec = {"project":PROJECT,"region":REGION,"instance":db,"account":mail,"role":role,
        "job":job,"deadline":args.deadline,"condition":condition,"schedule":fire.strftime("%M %H %d %m *")}
def call(*parts):
    return subprocess.check_output(["gcloud",*parts,"--project",PROJECT,"--quiet","--format=json"],timeout=160)
role_path="projects/"+PROJECT+"/roles/"+role
binding=["--member","serviceAccount:"+mail,"--role",role_path,"--condition",
         "title="+condition["title"]+",expression="+condition["expression"]]
def receipt(created):
    temporary = args.receipt.with_suffix(".tmp")
    temporary.write_text(json.dumps({"spec":spec, "created":created}, indent=2))
    temporary.replace(args.receipt)

def remove(created):
    commands = {
        "job": ("scheduler","jobs","delete",job,"--location",REGION),
        "binding": ("projects","remove-iam-policy-binding",PROJECT,*binding),
        "role": ("iam","roles","delete",role),
        "account": ("iam","service-accounts","delete",mail),
    }
    for kind in reversed(created.copy()):
        call(*commands[kind])
        created.remove(kind)
        receipt(created)

if args.action=="plan":
    print(json.dumps(spec,indent=2))
elif args.action=="arm":
    now=dt.datetime.now(dt.timezone.utc)
    if not now < fire < deadline <= now+dt.timedelta(hours=4):
        raise SystemExit("outside the authorized four-hour workload window")
    args.receipt.parent.mkdir(parents=True,exist_ok=True)
    with args.receipt.open("x") as f: json.dump({"spec":spec,"created":[]},f)
    created=[]
    def mark(kind):
        created.append(kind)
        receipt(created)
    try:
        for item in json.loads(call("sql","instances","list")):
            if item["name"]==db:raise ValueError("database name already exists")
        call("iam","service-accounts","create",account,"--display-name",name+" SQL expiry only")
        mark("account")
        call("iam","roles","create",role,"--title",name+" single database expiry","--permissions","cloudsql.instances.delete","--stage","GA")
        mark("role")
        call("projects","add-iam-policy-binding",PROJECT,*binding)
        mark("binding")
        uri=f"https://sqladmin.googleapis.com/sql/v1beta4/projects/{PROJECT}/instances/{db}"
        call("scheduler","jobs","create","http",job,"--location",REGION,"--schedule",spec["schedule"],"--time-zone","Etc/UTC",
             "--description",name+" one-window qualification expiry","--uri",uri,"--http-method","DELETE",
             "--oauth-service-account-email",mail,"--max-retry-attempts","5","--max-retry-duration","20m")
        mark("job")
        remote=json.loads(call("scheduler","jobs","describe",job,"--location",REGION))
        target=remote["httpTarget"]
        if (remote["state"] != "ENABLED" or remote["schedule"] != spec["schedule"]
                or remote["timeZone"] != "Etc/UTC" or target["uri"] != uri
                or target["httpMethod"] != "DELETE" or target["oauthToken"]["serviceAccountEmail"] != mail):
            raise ValueError("expiry job readback differs")
        print("Verified scheduled deletion",db,"at",fire.isoformat())
    except Exception:
        remove(created)
        raise
else:
    record=json.loads(args.receipt.read_bytes())
    if record["spec"]!=spec: raise SystemExit("receipt differs from requested qualification")
    if any(i["name"]==db for i in json.loads(call("sql","instances","list"))):
        raise SystemExit("keep expiry armed until the instance is absent")
    remove(record["created"])
    print("Removed SQL expiry controls")
