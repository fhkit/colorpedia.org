#!/usr/bin/env python3
"""End-to-end checks of a running colorpedia API: the GraphQL answers and the HTTP around them.

    python3 api/tests/e2e.py [http://localhost:3000]

Start the server first, e.g. `PORT=3000 api/target/aosabi/dist/colorpedia-api-server`. The checks
only read, so they can run against a deployed API as well. Standard library only.
"""

import json
import sys
import urllib.error
import urllib.parse
import urllib.request
import zlib

BASE = (sys.argv[1] if len(sys.argv) > 1 else "http://localhost:3000").rstrip("/")
GRAPHQL = BASE + "/graphql"
# Straight to the server, whatever proxy the environment names.
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))
failures = []


def http(method, url, body=None, headers=None):
    """(status, headers, body text) of one request; an HTTP error status is an answer too."""
    request = urllib.request.Request(url, data=body, method=method, headers=headers or {})
    try:
        with OPENER.open(request, timeout=10) as answer:
            status, headers, raw = answer.status, answer.headers, answer.read()
    except urllib.error.HTTPError as error:
        status, headers, raw = error.code, error.headers, error.read()
    if headers.get("content-encoding") == "deflate":
        raw = zlib.decompress(raw)
    return status, headers, raw.decode("utf-8", "replace")


def gql(query, headers=None):
    """The parsed answer of a POST of `query` to /graphql."""
    body = json.dumps({"query": query}).encode("utf-8")
    status, _, text = http("POST", GRAPHQL, body, {"content-type": "application/json", **(headers or {})})
    return status, json.loads(text)


def check(what, ok, detail=""):
    print(("ok    " if ok else "FAIL  ") + what + ("" if ok else f"  -- {detail}"))
    if not ok:
        failures.append(what)


def data(query):
    status, answer = gql(query)
    if status != 200 or "errors" in answer:
        check(query, False, f"{status} {answer}")
        return {}
    return answer["data"]


# --- The queries ------------------------------------------------------------------------------
d = data('{ name(color: "#ff8493") { hex exact name distance alternatives { distance } } }')
n = d.get("name", {})
check("an exact color names itself", n.get("exact") is True and n.get("name") == "Vivid Pink (ISCC-NBS)", n)
check("alternatives come nearest first", [a["distance"] for a in n.get("alternatives", [])]
      == sorted(a["distance"] for a in n.get("alternatives", [])), n)

d = data('{ en: name(color: "#fe0102", language: EN) { name exact color { hex } }'
         '  de: name(color: "#0f4d92", language: DE) { name } }')
check("the nearest English name of #fe0102 is Red", d.get("en", {}).get("name") == "Red", d)
check("German names are those the site shows (no bare Blau)", d.get("de", {}).get("name") not in (None, "Blau"), d)

d = data('{ a: name(color: "Blau") { hex } b: name(color: "Gelb") { hex }'
         '  c: name(color: "RAL 9005", standard: RAL) { exact name code }'
         '  d: name(color: "rebeccapurple", standard: CSS) { exact name code }'
         '  e: name(color: "Classic Blue", standard: PANTONE) { exact code } }')
check("a shared German name means the canonical color", (d.get("a", {}).get("hex"), d.get("b", {}).get("hex"))
      == ("#0000ff", "#ffff00"), d)
check("RAL 9005 is Tiefschwarz", d.get("c") == {"exact": True, "name": "Tiefschwarz", "code": "RAL 9005"}, d)
check("the CSS name of rebeccapurple", d.get("d") == {"exact": True, "name": "rebeccapurple", "code": "rebeccapurple"}, d)
check("a Pantone color of the year", d.get("e") == {"exact": True, "code": "Pantone 19-4052"}, d)

d = data('{ name(color: "color(display-p3 1 0 0)") { inGamut hex } }')
check("a P3 color is outside sRGB and gamut-mapped", d.get("name", {}).get("inGamut") is False
      and d["name"]["hex"].startswith("#"), d)

d = data('{ nearest(color: "oklch(0.6 0.1 250)", limit: 7, standard: CSS, family: BLUES)'
         '  { distance color { css family } } }')
near = d.get("nearest", [])
check("nearest honours limit, standard and family", len(near) == 7 and all(
    m["color"]["css"] and m["color"]["family"] == "BLUES" for m in near), near)

d = data('{ a: color(hex: "663399") { name css rgb { r g b } } b: color(hex: "#123457") { name } }')
check("color by hex", d.get("a") == {"name": "Rebecca Purple", "css": ["rebeccapurple"],
                                     "rgb": {"r": 102, "g": 51, "b": 153}}, d)
check("an unnamed hex is null", "b" in d and d["b"] is None, d)

d = data('{ a: search(text: "weiss", limit: 3) { hex } b: search(text: "kobai") { names { ja } } }')
check("search folds ß and case", [c["hex"] for c in d.get("a", [])][:1] == ["#ffffff"], d)
check("search reads romaji", any("紅梅色" in c["names"]["ja"] for c in d.get("b", [])), d)

d = data('{ css: colors(standard: CSS, limit: 1) { total } page: colors(family: PURPLES, offset: 5, limit: 3)'
         '  { total items { hex } } stats { colors names families { colors } } }')
check("139 colors carry the 148 CSS keywords", d.get("css", {}).get("total") == 139, d)
check("a page has its limit", len(d.get("page", {}).get("items", [])) == 3, d)
stats = d.get("stats", {})
check("stats add up", stats.get("colors", 0) > 3000
      and sum(f["colors"] for f in stats.get("families", [])) == stats.get("colors"), stats)

# --- Errors -----------------------------------------------------------------------------------
status, answer = gql('{ name(color: "not a color") { hex } }')
error = (answer.get("errors") or [{}])[0]
check("a bad color is BAD_USER_INPUT with its argument", error.get("extensions", {}).get("code") == "BAD_USER_INPUT"
      and error["extensions"].get("details", {}).get("argument") == "color", answer)
status, answer = gql('{ nearest(color: "red", limit: 1000) { name } }')
check("a limit out of range is refused", "limit is 1 to 100" in json.dumps(answer), answer)
status, answer = gql("{ nope }")
check("an unknown field fails validation", (answer.get("errors") or [{}])[0].get("extensions", {}).get("code")
      == "GRAPHQL_VALIDATION_FAILED", answer)
status, answer = gql("{ " + " ".join(f"a{i}: stats {{ colors }}" for i in range(500)) + " }")
check("a document over 2,000 tokens is refused", "2000 tokens" in json.dumps(answer), answer)

# --- HTTP -------------------------------------------------------------------------------------
status, _, text = http("GET", GRAPHQL + "?" + urllib.parse.urlencode({"query": "{ stats { colors } }"}))
check("GET /graphql answers a query", status == 200 and '"colors"' in text, f"{status} {text[:200]}")
status, headers, _ = http("OPTIONS", GRAPHQL, headers={
    "Origin": "https://colorpedia.org", "Access-Control-Request-Method": "POST",
    "Access-Control-Request-Headers": "content-type"})
check("CORS preflight allows every site", status == 204 and headers.get("access-control-allow-origin") == "*",
      f"{status} {dict(headers)}")
status, headers, _ = http("POST", GRAPHQL, json.dumps({"query": "{ stats { colors } }"}).encode(),
                          {"content-type": "application/json", "Origin": "https://example.com"})
check("answers carry Access-Control-Allow-Origin: *", headers.get("access-control-allow-origin") == "*",
      dict(headers))
status, headers, text = http("POST", GRAPHQL, json.dumps({"query": "{ colors(limit: 200) { items { hex } } }"}).encode(),
                             {"content-type": "application/json", "Accept-Encoding": "deflate"})
check("answers are deflated on request", status == 200 and headers.get("content-encoding") == "deflate"
      and len(json.loads(text)["data"]["colors"]["items"]) == 200, f"{status} {dict(headers)}")
big = json.dumps({"query": "{ stats { colors } }", "padding": "x" * 20000}).encode()
status, _, _ = http("POST", GRAPHQL, big, {"content-type": "application/json"})
check("a body over 16 KiB is refused with 413", status == 413, status)
for path in ("/", "/colors", "/api/name", "/graphql/extra"):
    status, _, _ = http("GET", BASE + path)
    check(f"GET {path} is 404: GraphQL is the only route", status == 404, status)

print(f"\n{len(failures)} failure(s)" if failures else "\nall checks passed")
sys.exit(1 if failures else 0)
