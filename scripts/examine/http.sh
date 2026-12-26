#!/usr/bin/env bash
# shellcheck shell=bash
# scripts/examine/http.sh — sourced by scripts/examine-foundry, never run alone.
#
# HTTP as a browser would: cookies, CSRF, sign-in, the get/post/post-file
# requests, and the page reader that prints what an answer shows.
#
# It defines functions only; the globals they use are set at the top of
# scripts/examine-foundry.

# ---- HTTP as a browser would -------------------------------------------------

# A path of this Foundry for whatever the server or the caller gave.
local_url() {
  local target="$1" current="$2"
  case "$target" in
    "$PUBLIC_URL"/* | "$PUBLIC_URL") printf '%s%s\n' "$BASE" "${target#"$PUBLIC_URL"}" ;;
    "$BASE"/* | "$BASE") printf '%s\n' "$target" ;;
    # The Slack double's approval screen, as a browser would visit Slack's.
    "$SLACK_BASE"/*) printf '%s\n' "$target" ;;
    //* | http://* | https://*) return 1 ;;
    /*) printf '%s%s\n' "$BASE" "$target" ;;
    \?*) printf '%s%s\n' "${current%%\?*}" "$target" ;;
    *) printf '%s/%s\n' "${current%/*}" "$target" ;;
  esac
}

csrf_of() {
  [ -f "$1" ] || return 0
  awk '$6 == "foundry_csrf" { v = $7 } END { if (v != "") print v }' "$1"
}

has_session() {
  [ -f "$1" ] && awk '$6 == "foundry_session" { f = 1 } END { exit !f }' "$1"
}

# http VIEWER METHOD PATH [key=value ...]: the request with the viewer's cookies,
# the CSRF token a form carries, and redirects followed within this Foundry.
# Leaves the last answer in $STATE_DIR/last.{headers,body} and sets
# HTTP_STATUS, HTTP_CODE, HTTP_TYPE, HTTP_FINAL, HTTP_REDIRECTED, HTTP_LEFT.
#
# METHOD is GET, POST, or UPLOAD for the multipart POST an upload form makes:
# a <name>=@<file> field becomes the file part, every other field a text part,
# and the token goes in the x-csrf-token header, which is where Foundry's
# csrf_middleware reads it for a multipart body — the urlencoded _csrf field a
# plain POST sends is not read for one, so an upload without that header is
# refused however good its cookies are. The rest (the jar, the sign-in, the
# redirects, what is reported) is one path for all three.
http() {
  local viewer="$1" method="$2" path="$3"
  shift 3
  local upload=
  if [ "$method" = UPLOAD ]; then
    upload=1
    method=POST
  fi
  local jar="$JARS/$viewer.txt" url hops=0
  [ "$viewer" = signed-out ] && jar="$JARS/signed-out.txt"
  case "$path" in /*) ;; *) path="/$path" ;; esac
  url="$BASE$path"
  local fields=("$@")
  if [ "$method" = POST ] && [ -z "$(csrf_of "$jar")" ]; then
    # A browser holds the token from the page the form was on.
    curl -s -o /dev/null --max-time 30 -b "$jar" -c "$jar" "$BASE/" || true
  fi
  HTTP_REDIRECTED=
  HTTP_LEFT=
  while :; do
    local args=(-s -S --max-time 30 -o "$STATE_DIR/last.body" -D "$STATE_DIR/last.headers"
      -b "$jar" -c "$jar")
    local f
    if [ -n "$upload" ] && [ "$method" = POST ]; then
      local token
      token=$(csrf_of "$jar")
      [ -n "$token" ] ||
        die "no foundry_csrf cookie for $viewer, so no upload of theirs can carry the header the app requires"
      # hx-request as csrf-upload.js sends it, so the answer is the fragment
      # the page appends rather than a redirect back to the whole page.
      args+=(-H "x-csrf-token: $token" -H "hx-request: true")
      for f in "${fields[@]+"${fields[@]}"}"; do
        case "$f" in
          # Only --form reads a leading @ as a file; a text part is sent with
          # --form-string, which reads nothing in the value.
          *=@*) args+=(--form "${f%%=@*}=@${f#*=@}") ;;
          *) args+=(--form-string "$f") ;;
        esac
      done
    elif [ "$method" = POST ]; then
      args+=(-X POST --data-urlencode "_csrf=$(csrf_of "$jar")")
      for f in "${fields[@]+"${fields[@]}"}"; do
        args+=(--data-urlencode "$f")
      done
    fi
    curl "${args[@]}" "$url" || die "the request to $path did not complete"
    HTTP_STATUS=$(tr -d '\r' <"$STATE_DIR/last.headers" | { grep -E '^HTTP/' || true; } | tail -n1)
    HTTP_CODE=$(printf '%s' "$HTTP_STATUS" | awk '{ print $2 }')
    HTTP_TYPE=$(header content-type)
    local location
    location=$(header location)
    case "$HTTP_CODE" in
      301 | 302 | 303 | 307 | 308) ;;
      *) break ;;
    esac
    [ -n "$location" ] || break
    local next
    if ! next=$(local_url "$location" "$url"); then
      HTTP_LEFT="$location"
      break
    fi
    hops=$((hops + 1))
    [ "$hops" -le 10 ] || die "more than 10 redirects from $path"
    HTTP_REDIRECTED=1
    url="$next"
    case "$HTTP_CODE" in 307 | 308) ;; *) method=GET ;; esac
  done
  HTTP_FINAL="${url#"$BASE"}"
}

# The last value of one response header, or nothing.
header() {
  tr -d '\r' <"$STATE_DIR/last.headers" | { grep -i "^$1:" || true; } | tail -n1 | cut -d' ' -f2-
}

sign_in() {
  local viewer="$1" email="$2"
  local jar="$JARS/$viewer.txt"
  curl -s -o /dev/null --max-time 30 -b "$jar" -c "$jar" "$BASE/sign-in" || true
  http "$viewer" POST /sign-in "email=$email" "password=$PASSWORD"
  has_session "$jar" || die "$viewer could not sign in"
}

email_of() {
  case "$1" in
    priya) echo priya.raman@example.org ;;
    tomas) echo tomas.rivera@example.org ;;
    lena) echo lena.park@example.org ;;
    omar) echo omar.haddad@example.org ;;
    rosa) echo rosa.lind@example.org ;;
    kai) echo kai.tanaka@example.org ;;
  esac
}

vm_request() {
  local method="$1" viewer="$2" path="$3"
  shift 3
  vm_require_running
  if [ "$viewer" != signed-out ] && ! has_session "$JARS/$viewer.txt"; then
    sign_in "$viewer" "$(email_of "$viewer")"
  fi
  http "$viewer" "$method" "$path" "$@"
  printf 'status: %s\n' "$HTTP_STATUS"
  printf 'content-type: %s\n' "${HTTP_TYPE:-none}"
  if [ -n "$HTTP_REDIRECTED" ]; then
    printf 'final-url: %s%s\n' "$PUBLIC_URL" "$HTTP_FINAL"
  fi
  if [ -n "$HTTP_LEFT" ]; then
    printf 'redirect-not-followed (leaves this Foundry): %s\n' "$HTTP_LEFT"
  fi
  python3 -I -c "$(extract_py)" "$STATE_DIR/last.body" "${HTTP_TYPE:-}"
}

extract_py() {
  cat <<'PY'
import html, re, sys
from html.parser import HTMLParser

body_path, content_type = sys.argv[1], sys.argv[2]
raw = open(body_path, "rb").read().decode("utf-8", "replace")

if "html" not in content_type.lower():
    print()
    text = raw if len(raw) <= 20000 else raw[:20000] + "\n[... cut at 20000 characters]"
    print(text.rstrip())
    sys.exit(0)

VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta",
        "param", "source", "track", "wbr"}
SKIP = {"script", "style", "template", "noscript", "head", "svg"}
BLOCK = {"p", "div", "section", "article", "header", "footer", "main", "aside", "nav",
         "h1", "h2", "h3", "h4", "h5", "h6", "li", "ul", "ol", "table", "thead", "tbody",
         "tr", "form", "fieldset", "legend", "pre", "blockquote", "dl", "dt", "dd",
         "details", "summary", "figure", "figcaption", "hr", "option", "dialog", "label",
         "button", "select", "textarea"}

class Node:
    def __init__(self, tag, attrs, parent):
        self.tag, self.attrs, self.parent, self.children = tag, dict(attrs), parent, []

class Tree(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = Node("#root", [], None)
        self.cur = self.root
    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs, self.cur)
        self.cur.children.append(node)
        if tag not in VOID:
            self.cur = node
    def handle_startendtag(self, tag, attrs):
        self.cur.children.append(Node(tag, attrs, self.cur))
    def handle_endtag(self, tag):
        n = self.cur
        while n is not None and n.tag != tag:
            n = n.parent
        if n is not None and n.parent is not None:
            self.cur = n.parent
    def handle_data(self, data):
        self.cur.children.append(data)

tree = Tree()
tree.feed(raw)
tree.close()

def classes(n):
    return (n.attrs.get("class") or "").split()

def find(n, pred):
    if isinstance(n, str):
        return None
    if pred(n):
        return n
    for c in n.children:
        hit = find(c, pred)
        if hit is not None:
            return hit
    return None

title_node = find(tree.root, lambda n: n.tag == "title")
root = (find(tree.root, lambda n: n.tag == "main")
        or find(tree.root, lambda n: "app-shell__content" in classes(n))
        or find(tree.root, lambda n: n.tag == "body")
        or tree.root)

def hidden(n):
    if n.tag in SKIP:
        return True
    if "hidden" in n.attrs or n.attrs.get("aria-hidden") == "true":
        return True
    if re.search(r"display\s*:\s*none", n.attrs.get("style") or ""):
        return True
    if n.tag == "aside" and "sidebar" in classes(n):
        return True
    if n.tag == "input" and (n.attrs.get("type") or "").lower() == "hidden":
        return True
    return False

def norm(s):
    return re.sub(r"\s+", " ", s).strip()

lines, links, forms = [], [], []
buf = []

def flush():
    t = norm("".join(buf))
    if t:
        lines.append(t)
    buf.clear()

def text_of(n):
    if isinstance(n, str):
        return n
    if hidden(n):
        return ""
    if n.tag == "br":
        return " "
    if n.tag == "input" and (n.attrs.get("type") or "").lower() in ("submit", "button"):
        return " " + (n.attrs.get("value") or "") + " "
    return "".join(text_of(c) for c in n.children)

def field_list(form):
    out, buttons = [], []
    def visit(n):
        if isinstance(n, str):
            return
        name = n.attrs.get("name")
        kind = (n.attrs.get("type") or "").lower()
        if n.tag == "input":
            if kind in ("submit", "button"):
                buttons.append(n.attrs.get("value") or "")
                if name:
                    out.append(f"{name}={n.attrs.get('value') or ''}")
            elif name and name != "_csrf":
                value = n.attrs.get("value")
                if kind in ("checkbox", "radio"):
                    mark = " (checked)" if "checked" in n.attrs else ""
                    out.append(f"{name}={value or 'on'} [{kind}{mark}]")
                elif kind == "password" or value is None or value == "":
                    out.append(f"{name} [{kind or 'text'}]")
                else:
                    out.append(f"{name}={value}" + (f" [{kind}]" if kind and kind != "hidden" else ""))
            return
        if n.tag == "select" and name:
            options = []
            def opts(m):
                if isinstance(m, str):
                    return
                if m.tag == "option":
                    v = m.attrs.get("value")
                    label = norm(text_of(m))
                    options.append((v if v is not None else label) + ("*" if "selected" in m.attrs else ""))
                for c in m.children:
                    opts(c)
            opts(n)
            out.append(f"{name} one of: " + ", ".join(options))
            return
        if n.tag == "textarea" and name:
            out.append(f"{name} [textarea]")
            return
        if n.tag == "button":
            buttons.append(norm(text_of(n)))
            if name:
                out.append(f"{name}={n.attrs.get('value') or ''}")
        for c in n.children:
            visit(c)
    visit(form)
    return out, buttons

def walk(n, in_pre=False):
    if isinstance(n, str):
        if in_pre:
            buf.append(n)
        else:
            buf.append(n)
        return
    if hidden(n):
        return
    if n.tag == "pre":
        flush()
        for line in "".join(text_of(c) for c in n.children).splitlines():
            if line.strip():
                lines.append(line.rstrip())
        return
    if n.tag == "a" and "href" in n.attrs:
        label = norm(text_of(n)) or norm(n.attrs.get("aria-label") or n.attrs.get("title") or "")
        links.append((label, n.attrs["href"]))
    if n.tag == "form":
        fields, buttons = field_list(n)
        method = (n.attrs.get("method") or "get").upper()
        action = n.attrs.get("action") or "(this page)"
        entry = f"form: {method} {action}"
        if fields:
            entry += " fields: " + "; ".join(fields)
        if buttons:
            entry += " buttons: " + "; ".join(b for b in buttons if b)
        forms.append(entry)
    if n.tag == "br":
        flush()
        return
    if n.tag == "input" and (n.attrs.get("type") or "").lower() in ("submit", "button"):
        buf.append(" " + (n.attrs.get("value") or "") + " ")
        return
    block = n.tag in BLOCK
    if block:
        flush()
    for c in n.children:
        walk(c)
    if block:
        flush()
    elif n.tag in ("td", "th"):
        buf.append(" ")

if title_node is not None:
    print("title: " + norm(text_of(title_node)))
walk(root)
flush()
print()
for line in lines:
    print(line)
print()
for label, href in links:
    print(f"link: {label} -> {href}")
for entry in forms:
    print(entry)
PY
}
