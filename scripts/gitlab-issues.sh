#!/usr/bin/env bash
# 只读列出 GitLab 上当前 token 可见的全部项目里 state=opened 的 issue。
# 用法：scripts/gitlab-issues.sh [项目path 过滤，如 TuxINT/zmuse]
# 环境：GITLAB_URL（默认 http://10.42.0.45:8929）
#       GITLAB_TOKEN_FILE（默认 ~/.secrets/gitlab-agent.token）
set -euo pipefail

GITLAB_URL="${GITLAB_URL:-http://10.42.0.45:8929}"
TOKEN_FILE="${GITLAB_TOKEN_FILE:-$HOME/.secrets/gitlab-agent.token}"
FILTER="${1:-}"

[ -r "$TOKEN_FILE" ] || { echo "缺少 token 文件：$TOKEN_FILE" >&2; exit 1; }
TOKEN="$(tr -d '[:space:]' < "$TOKEN_FILE")"

GITLAB_URL="$GITLAB_URL" TOKEN="$TOKEN" FILTER="$FILTER" python3 - <<'PY'
import json, os, sys, urllib.error, urllib.parse, urllib.request

base = os.environ["GITLAB_URL"].rstrip("/") + "/api/v4"
token = os.environ["TOKEN"]
filt = os.environ.get("FILTER", "")

def api(path):
    req = urllib.request.Request(base + path, headers={"PRIVATE-TOKEN": token})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.headers, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        sys.exit(f"GET {path} 失败：HTTP {e.code} {e.read().decode(errors='replace')[:300]}")
    except Exception as e:
        sys.exit(f"GET {path} 失败：{e}")

# 1. 全量拉项目（翻页）
projects, page = [], 1
while True:
    h, batch = api(f"/projects?membership=true&simple=true&per_page=100&page={page}")
    projects += batch
    nxt = h.get("X-Next-Page", "")
    if not nxt:
        break
    page = int(nxt)

if filt:
    projects = [p for p in projects if p["path_with_namespace"] == filt]
    if not projects:
        sys.exit(f"找不到项目：{filt}")

# 2. 每个项目全量拉 opened issue（翻页）并与 X-Total 对账
rows, problems = [], []
for p in projects:
    pid, path = p["id"], p["path_with_namespace"]
    page, got, expected = 1, [], 0
    while True:
        h, batch = api(f"/projects/{urllib.parse.quote(str(pid), safe='')}/issues"
                       f"?state=opened&per_page=100&page={page}")
        expected = int(h.get("X-Total", "0"))
        got += batch
        nxt = h.get("X-Next-Page", "")
        if not nxt:
            break
        page = int(nxt)
    if len(got) != expected:
        problems.append(f"{path}: 拉取 {len(got)} 条 != X-Total {expected}")
    for i in got:
        rows.append({
            "project": path,
            "iid": i["iid"],
            "title": i["title"],
            "labels": ",".join(i.get("labels") or []) or "-",
            "assignees": ",".join(a["username"] for a in (i.get("assignees") or [])) or "-",
            "updated_at": i.get("updated_at", ""),
            "web_url": i.get("web_url", ""),
        })

print(f"# GitLab opened issues（{len(projects)} 个项目，API {base}）\n")
print(f"共 {len(rows)} 条：\n")
for r in rows:
    print(f"- **{r['project']}#{r['iid']}** {r['title']}")
    print(f"  - assignee: {r['assignees']} | labels: {r['labels']} | updated: {r['updated_at']}")
    print(f"  - {r['web_url']}")
if problems:
    print("\n## 对账失败（未查全，需要重查）")
    for x in problems:
        print("- " + x)
    sys.exit(2)
print("\n对账通过：每个项目拉取数 == X-Total。")
PY
