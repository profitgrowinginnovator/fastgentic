# Offline analysis of the frozen tab-separated extracts. Run with jq -n -r.
def rows:
  split("\n") | map(select(length > 0) | split("\t")) |
  .[0] as $keys | .[1:] | map(
    . as $values |
    if length != ($keys | length) then error("invalid TSV row") else
      reduce range(0;length) as $i ({}; .[$keys[$i]] = $values[$i])
    end);
def require($ok; $why): if $ok then . else error($why) end;
def count(f): map(select(f)) | length;
def percentile($p): if length == 0 then "-" else sort[(((length * $p) | ceil) - 1)] end;
def stats: [length, percentile(0.5), percentile(0.95), (max // "-")];
def delta($to;$from): ($to|fromdateiso8601) - ($from|fromdateiso8601);
def workflow:
  [length, count(.result=="success"), count(.result=="failure"),
   count(.result=="cancelled"), count(.result=="open"), (map(.attempts-1)|add),
   (map(select(.result!="open") | delta(.updated;.created)) | stats[]),
   (map(select(.result=="success") | delta(.updated;.created)) | stats[])];
def job:
  [length, count(.result=="success"), count(.result=="failure"), count(.result=="cancelled"),
   (map(.queue) | stats[]), (map(.duration) | stats[]), (map(.duration)|add)];
def tally(f): map(f|select(.!="-")|tonumber) | add // 0;
def cache:
  [length,tally(.restored),tally(.miss),tally(.ok),
   (map(.restore_s|select(.!="-")|tonumber)|stats[]),tally(.restore_s)];
def timing(f): map(f|select(.!="-")|tonumber) | [stats[],add];
($runs|rows|map(.attempts |= tonumber)) as $r |
($r|INDEX(.run)) as $index |
($jobs|rows|map(.attempt |= tonumber |
  .copy = (.started < .created) |
  .identity = [.run,.name,.started,.completed,.result] |
  .scope = $index[.run])) as $raw |
($raw|map(select(.copy|not))|INDEX(.identity|tojson)) as $original |
require(($r|length)==($index|length); "duplicate run") |
require(($raw|length)==($raw|unique_by(.job)|length); "duplicate job id") |
require(all($raw[]; .scope and .attempt>=1 and .attempt<=.scope.attempts); "unknown run or attempt") |
require(all($r[]; . as $run | ($raw|count(.run==$run.run))==($run.job_rows|tonumber)); "missing job rows") |
require(all($r[]; . as $run | ([$raw[]|select(.run==$run.run)|.attempt]|unique)==[range(1;$run.attempts+1)]); "missing attempt") |
require(all($raw[]|select(.copy); .assigned=="true" and .result=="success" and
  ($original[.identity|tojson] as $prior | $prior and $prior.attempt<.attempt)); "unexplained clock inversion") |
($raw|map(select(.copy|not))) as $j |
($j|map(select(.assigned=="true" and .result!="open" and .result!="skipped") |
  .queue = delta(.started;.created) | .duration = delta(.completed;.started))) as $assigned |
require(all($assigned[]; .queue>=0 and .duration>=0); "negative duration") |
($j|map(select(.assigned=="false" and .result=="cancelled" and .completed>.created) |
  .wait = delta(.completed;.created))) as $waiting |
($assigned|map(select(.restored!="-"))) as $cache |
($r|map(select(.recent=="true"))) as $recent |
($r|map(select(.publication=="true"))) as $main |
($recent|map(select(.event=="pull_request" and
   (.workflow=="quality-security" or .workflow=="embedded-sdk")))|group_by(.head)|
 map(select(length==2 and (unique_by(.workflow)|length)==2 and all(.[];.result=="success")) |
     delta((map(.updated)|max);(map(.created)|min)))) as $pr |
($assigned|map(select(.scope.recent=="true"))) as $recentJobs |
(["cohort","runs","pass","fail","cancel","open","retries","closed","p50","p95","max","green","p50","p95","max"],
 (["union"] + ($r|workflow)), (["main publish"] + ($main|workflow)), (["latest"] + ($recent|workflow)),
 ($recent|group_by(.workflow)[] | [.[0].workflow]+workflow),
 ($recent|group_by(.event)[] | [.[0].event]+workflow),
 (["green quality+SDK heads","n","p50","p95","max"]), (["wall"]+($pr|stats)),
 ["raw jobs",($raw|length),"copies",($raw|count(.copy)),"skipped",($j|count(.result=="skipped")),"open",($j|count(.result=="open"))],
 ["assigned","jobs","pass","fail","cancel","queued","p50","p95","max","executed","p50","p95","max","total"],
 (["union"]+($assigned|job)), (["latest"]+($recentJobs|job)),
 (["main publish"]+($assigned|map(select(.scope.publication=="true"))|job)),
 ($assigned|group_by(.runner)[] | [.[0].runner]+job),
 ($recentJobs|group_by(.runner)[] | ["recent "+.[0].runner]+job),
 ($assigned|group_by(.name)[] | [.[0].name]+job),
 ["unassigned positive waits","n","p50","p95","max"],
 ($waiting|group_by(.annotation,.runner)[] | [.[0].annotation,.[0].runner]+(map(.wait)|stats)),
 ["cache","jobs","restored","miss","ok","timed","p50","p95","max","total"],
 (["sample"]+($cache|cache)),
 ($cache|group_by(.name|split(" (")[0])[]|[.[0].name|split(" (")[0]]+cache),
 ($cache|map(select(.name|startswith("Model SDK")))|group_by(.restored)[]|
  ["model restored="+.[0].restored]+(map(.duration)|stats)),
 ($cache|map(select(.name|startswith("Model SDK")))|group_by(.runner,.restored)[]|
  [.[0].runner, "restored="+.[0].restored]+(map(.duration)|stats)),
 ["step","n","p50","p95","max","total"],
 (["audit install"]+($recentJobs|timing(.audit_install_s))),
 (["distribution tests"]+($recentJobs|timing(.dist_test_s))),
 (["CodeQL Rust analysis"]+($recentJobs|map(select(.name=="Analyze (rust)"))|timing(.analysis_s))),
 ["main run","attempts","outcome","wall","publish outcomes","failed jobs","capacity"],
 ($main[] | . as $run | ($j|map(select(.run==$run.run))) as $jobs |
  [.run,.attempts,.result,delta(.updated;.created),
   ($jobs|map(select(.name=="publish")|.result)|join(",")),
   ($jobs|count(.result=="failure")),($jobs|count(.annotation=="capacity"))])
) | @tsv
