"""One manual, anonymous availability sample; never a product service or a CI test.
No login, cookies, alternate endpoints, URL parameters from the user, raw output or files.
"""
import concurrent.futures
import datetime
import json
import re
import pathlib
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
import urllib.robotparser

UA = "AgentDeck-SourceCheck/0.1 (+https://github.com/James-FS/AgentDeck)"
LIMIT = 2 * 1024 * 1024
# These are review candidates, not a runtime network grant.
CANDIDATES = {
    "zhihu": ("https://www.zhihu.com/hot", "policy"),
    "weibo": ("https://weibo.com/ajax/side/hotSearch", "policy"),
    "baidu": ("https://top.baidu.com/board?tab=realtime", "baidu"),
    "bilibili": ("https://api.bilibili.com/x/web-interface/popular", "bilibili"),
    "v2ex": ("https://www.v2ex.com/api/topics/hot.json", "v2ex"),
    "ithome": ("https://m.ithome.com/rankm/", "ithome-day"),
    "github-trending": ("https://github.com/trending", "github"),
}


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def get(url):
    opener = urllib.request.build_opener(NoRedirect)
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept-Encoding": "identity"})
    try:
        with opener.open(req, timeout=12) as response:
            body = response.read(LIMIT + 1)
            if len(body) > LIMIT:
                raise ValueError("size-limit")
            return response.status, response.headers.get_content_type(), body
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get_content_type(), b""


def shape(kind, data):
    if kind == "baidu":
        match = re.search(r"<!--s-data:(.*?)-->", data, re.S)
        if not match:
            raise ValueError("missing-data-block")
        rows = json.loads(match[1])["data"]["cards"][0]["content"]
        return {"rows": len(rows), "valid": sum(bool(i.get("word") and i.get("rawUrl")) for i in rows)}
    if kind == "bilibili":
        obj = json.loads(data)
        if obj.get("code") != 0:
            return {"providerCode": obj.get("code")}
        rows = obj["data"]["list"]
        return {"rows": len(rows), "valid": sum(bool(i.get("title") and i.get("bvid")) for i in rows)}
    if kind == "v2ex":
        rows = json.loads(data)
        if not isinstance(rows, list):
            raise ValueError("missing-list")
        # Feed the real parser in memory, never put upstream content in argv, logs or our repository.
        checked = subprocess.run(
            ["node", "--input-type=module", "-e",
             "import {parseV2ex} from './model.mjs'; import {readFileSync} from 'node:fs';"
             "try { console.log(parseV2ex(readFileSync(0,'utf8')).length) } catch { process.exitCode=1 }"],
            cwd=pathlib.Path(__file__).resolve().parents[1], input=data, text=True,
            capture_output=True, timeout=5, check=False)
        if checked.returncode or not checked.stdout.strip().isdigit():
            raise ValueError("plugin-parser-rejected")
        return {"rows": len(rows), "valid": sum(bool(i.get("title") and i.get("id")) for i in rows),
                "pluginRows": int(checked.stdout.strip())}
    def html_rows(source):
        checked = subprocess.run(
            ["node", "--input-type=module", "-e",
             "import {parseHtmlBoard} from './html-boards.mjs';import {readFileSync} from 'node:fs';"
             "try { const rows=parseHtmlBoard(process.argv[1],readFileSync(0,'utf8'));"
             "console.log(JSON.stringify({parsedRows:rows.length,titledRows:rows.filter(x=>x.title).length,"
             "withDailyDelta:rows.filter(x=>x.starsToday!==undefined).length})) }catch {process.exitCode=1}", source],
            cwd=pathlib.Path(__file__).resolve().parents[1], input=data, text=True,
            capture_output=True, timeout=5, check=False)
        if checked.returncode:
            raise ValueError("plugin-parser-rejected")
        return json.loads(checked.stdout)

    if kind == "github":
        return {**html_rows("github-trending"), "repositoryRows": len(re.findall(r'<article\b[^>]*class="[^"]*\bBox-row\b', data, re.I))}
    return {**html_rows("ithome"), "dayLabel": "日榜" in data, "weekLabel": "周榜" in data,
            "articleLinksAllBoards": len(re.findall(r'(?:/html/\d+|/0/\d+/\d+)\.htm', data))}


def check(key, spec):
    url, kind = spec
    origin = urllib.parse.urlsplit(url)
    result = {"key": key, "host": origin.hostname}
    try:
        status, content_type, body = get("https://" + origin.hostname + "/robots.txt")
        result["robots"] = status
        if kind == "policy":
            # Published host rules exclude our agent. Do not treat an unreadable
            # rule file in this environment as permission to sample a ranking.
            return dict(result, outcome="policy-blocked; no board GET")
        if status == 200 and (content_type != "text/plain" or not body.strip()):
            return dict(result, outcome="robots indeterminate; no board GET")
        if status == 200:
            rules = urllib.robotparser.RobotFileParser()
            rules.parse(body.decode("utf-8", "replace").splitlines())
            if not rules.can_fetch(UA, url):
                return dict(result, outcome="robots disallow; no board GET")
        elif status not in (404, 410):
            return dict(result, outcome="robots unavailable; no board GET")
        status, content_type, body = get(url)
        result.update(status=status, type=content_type)
        if status != 200:
            return dict(result, outcome="HTTP refusal/error; no retry")
        result.update(bytes=len(body), shape=shape(kind, body.decode("utf-8")))
        return dict(result, outcome="sampled; shape and use terms require review")
    except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
        # Diagnostics do not disclose item content or redirect destinations.
        return dict(result, outcome=type(error).__name__)


if __name__ == "__main__":
    print(datetime.datetime.now(datetime.timezone.utc).isoformat())
    keys = sys.argv[1:] or list(CANDIDATES)
    if any(key not in CANDIDATES for key in keys):
        raise SystemExit("Unknown source key")
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
        for result in pool.map(lambda pair: check(*pair), [(key, CANDIDATES[key]) for key in keys]):
            print(json.dumps(result, ensure_ascii=False))
