#!/usr/bin/env python3
"""Check a chapter against the book's mechanical rules (STYLE.md, WRITERS.md).

  - the ladder: no term that TERMS.md says a LATER chapter teaches (its Check
    regex) in this chapter's prose, outside code blocks and outside the final
    bridge line (the last non-blank line of the file);
  - story, not commands: at most MAX_PROMPTS prompts (lines starting with
    "$ " inside code blocks); no "$ sudo"; no prompt that sources env.sh;
  - no empty emphasis (STYLE.md, No empty emphasis): no sentence that vouches
    for itself ("is real", "nothing is faked", "honestly", "genuine",
    "truly", "crucial", "robust", "let's", "simply", ...), case-insensitive;
    allowed only in code blocks, inline code, text inside double quotation
    marks (a person's words, a quoted source) and quotation blockquotes (not
    the book's own boxes);
  - banned words, everywhere outside code (the series' slop list: "is
    real", "honest", "genuinely", "byte for byte", "read aloud", "out
    loud", "the real thing" among them), hype ("blazing fast", "insanely",
    "10x engineer", ...), em dashes, CI / GitHub Actions / Windows / WSL /
    Docker claims (a line that says a system was "not tried" makes no claim,
    and passes);
  - times is x: a bare "x" between numbers in prose ("3 x 4") must be
    written with the times sign, "3 × 4";
  - self-contained: an earlier book of the series ("the JVM book", "the OS
    book", cortado, dunlin as books) is named only inside the chapter's one
    "Go deeper (optional)" box; at most one Go deeper box a chapter;
  - the names (STYLE.md, The names): brisk is never "official", "certified",
    "production-ready", "compatible" or "a drop-in" for anything, and never
    "the Disruptor" itself; no "drop-in" anywhere;
  - British spelling (STYLE.md, Language): colour, behaviour, centre,
    recognise, vectorise, initialise, ...; "optimize" and "optimization"
    keep the title's z, so "optimise" is flagged too;
  - the machine (STYLE.md, Numbers): the book's runs are on "an M4 Pro Mac";
    never "the author's Mac" or "my laptop"; and no promise of a time to the
    reader ("you will see 0.9 ns", "you should get 120 ns"): a reader's
    times differ, the text promises shapes and ratios;
  - Rust first, then Java (STYLE.md, Rust then Java): every numbered chapter
    has a "## N.k ..." section whose title names Java, and it is not the
    chapter's first section;
  - the boxes: MIN_GUESS to MAX_GUESS "> **Guess first.**" boxes, at most
    MAX_CURIOUS "> **For the curious" boxes, at most MAX_LINUX
    "> **On Linux (optional).**" boxes, and every "> **From the field"
    box links its primary source (a Markdown link to https://...);
  - the tutor: a question bank code/quiz/chNN.txt with QUIZ_MIN to QUIZ_MAX
    questions (code/quiz/README.md), and no time in any `accept: number`
    whose answer line has ns, µs or ms;
  - no home paths (the Mac's or Linux's users folder), and not this machine's login name
    or host name (read from the environment when the check runs), anywhere;
  - the header (between the "# N. Title" line and the first "## " section):
    no "Prerequisites:" line, at most 2 backticked paths, a "What you need:"
    paragraph, the repository written as [text]({{REPO}}) (never typed out)
    and `git checkout chNN` with this chapter's number (STYLE.md);
  - a "Tested on:" list that is a real Markdown list: a blank line after
    "Tested on:", then "- " items, the last line of the list being the
    <!-- LINUX-VERIFY --> marker; with --final, no marker left (the Linux
    verifier replaces it with a "- Linux:" line, VERIFY.md);
  - the chapter's by-hand numbers have a second calculator:
    code/brisk/examples/chNN_byhand.rs exists (std only; brisk-check.sh
    checks it does not use the brisk library);
  - the speed-up (STYLE.md, The promise): a "## N.k The running table"
    section, or a "running table" named in the chapter, so each chapter ends
    with its measured row;
  - a "## N.k What we learned" section;
  - with --final, short equations ("x = 3", "3 × 4") written with ordinary
    spaces around "=" or "×": the end sweep turns those spaces into
    non-breaking ones (U+00A0) so the PDF never splits them at a line end.

The reader check ("could a reader who has read only chapters 1..N-1 follow
every sentence?") is a reread by a person; this script only catches what a
regular expression can.

Usage: python3 code/tools/check-chapter.py [--final] [chNN-*.md ...]   (default: every chapter)
Exit status 1 if any problem is found.
"""
import getpass
import glob
import os
import re
import socket
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MAX_PROMPTS = 5
MIN_GUESS, MAX_GUESS = 2, 4   # "> **Guess first.**" boxes a chapter (TUTOR.md)
MAX_CURIOUS = 2               # "> **For the curious" boxes a chapter (STYLE.md)
MAX_LINUX = 2                 # "> **On Linux (optional).**" boxes a chapter (STYLE.md)
QUIZ_MIN, QUIZ_MAX = 6, 10    # questions in code/quiz/chNN.txt

BANNED = re.compile(
    r"\b(obviously|clearly|trivially|"
    r"of course|it is easy to see|surfaces?|surfaced|leverage|landscape|realm|tapestry|"
    r"unlock|empower|(?<!test )(?<!bench )harness(?!es)|intricate|pivotal|paramount|myriad|plethora|embark|testament|"
    r"game-changer|cutting-edge|state-of-the-art|in conclusion|in summary|"
    r"buckle up|under the hood|at its core|key takeaway|bottom line|magic(?! (number|value|bytes|string))|navigate|"
    r"elevate|foster|boasts|nuanced|holistic|ecosystem|"
    # hype (STYLE.md, Words and habits to avoid)
    r"blazing(ly)?[- ]fast|lightning[- ]fast|insanely|ludicrous(ly)?|10x engineer|rockstar|ninja|"
    r"mind-?blowing|jaw-?dropping|supercharge[ds]?|turbocharge[ds]?|"
    # the series' slop list (memory: no slop wording), banned even in quotes
    r"is real|are real|honest(ly)?|genuine(ly)?|byte[- ]for[- ]byte|read aloud|reads? (it |this |them )?aloud|"
    r"out loud|the real thing|"
    r"elegant(ly)?|magical)\b", re.I)
# No empty emphasis (STYLE.md): a sentence that vouches for itself instead of stating the fact. Allowed in code,
# inline code, "double-quoted" words (a person speaking, a quoted source) and quotation blockquotes.
EMPTY = re.compile(
    r"\b((is|are|was|were|it[’']s|that[’']s)( all| both| really| very)? real\b(?![-/])|real deal|not a toy|"
    r"nothing (here |in this \w+ )?(is|was|has been) (faked|fake|made up|staged|invented|simulated)|"
    r"truly|crucial(ly)?|seamless(ly)?|robust(ly|ness)?|powerful|journey|"
    r"dive into|diving into|dive in|deep dive|delve[sd]?|delving|let[’']s|let us|it[’']s worth noting|worth noting|"
    r"important to note|simply|trust me|rest assured|make no mistake|needless to say|it goes without saying|"
    r"really works|actually works|bit[- ]for[- ]bit|word[- ]for[- ]word|letter[- ]for[- ]letter|"
    r"character[- ]for[- ]character|to the (last )?byte|down to the (last )?(byte|bit)|every single|said aloud)\b", re.I)
QUOTED = re.compile(r'"[^"\n]*"|“[^”\n]*”')
# Self-contained (STYLE.md): an earlier book only inside a "Go deeper (optional)" box.
EARLIER = re.compile(r"\b(the|my|our|an?) (earlier |previous |last |other )?(TLS|PQ|post-quantum|MPC|ZK|zero-knowledge|"
                     r"messenger|Signal|VPN|WireGuard|crypto(graphy)?|SSH|io_uring|TCP(/IP)?|JVM|LLM|OAuth|"
                     r"inference(-engine)?|eBPF|OS|operating[- ]system|git|kernel[- ]modules?|DB|database|emulator|"
                     r"scale|scalable[- ]servers?|million[- ]connections|information[- ]theory|VMM|"
                     r"confidential[- ]computing) book\b|\bas (we )?(built|saw|learned|did) in\b|"
                     r"\b(read|see|reuse[sd]?|from) (pouch|veil|bedrock|hush|mum|huddle|conch|platodb|cortado|ember|"
                     r"dunlin|twig|mela|taar|fob)\b", re.I)
BOX = re.compile(r"^>\s*\*\*(Go deeper \(optional\)|For the curious|Guess first|From the field|On Linux)")
CURIOUS = re.compile(r"^>\s*\*\*For the curious")
DEEPER = re.compile(r"^>\s*\*\*Go deeper \(optional\)\.\*\*")
FIELD = re.compile(r"^>\s*\*\*From the field")
GUESS = re.compile(r"^>\s*\*\*Guess first\.\*\*")
LINUX = re.compile(r"^>\s*\*\*On Linux \(optional\)\.\*\*")
LINUX_LOOSE = re.compile(r"^>\s*\*\*On Linux")
# The names (STYLE.md): brisk is never official, certified or a drop-in, and it is not the Disruptor.
_CLAIM = r"(official|certified|compliant|conformant|compatible|endorsed|approved|production[- ]ready)"
NAMES = re.compile(r"\bbrisk\b[^.;:]{0,30}\b" + _CLAIM + r"\b|\b" + _CLAIM + r"\s+(\w+\s+){0,2}brisk\b|"
                   r"\bbrisk is (the|an?) (LMAX )?Disruptor\b|"
                   r"\bdrop-in\b|\bproduction[- ]ready\b|\bbattle-tested\b", re.I)
# British spelling (STYLE.md, Language); "optimize" and "optimization" keep the title's z, so "optimise" is flagged.
AMERICAN = re.compile(
    r"\b(colou?r(?<!colour)(s|ed|ing|ful)?|behavior(s|al)?|favor(s|ed|ite|ites|able)?|honor(s|ed|able)?|"
    r"neighbor(s|hood|ing)?|labor|humor|rumor(s)?|"
    r"center(s|ed)?|catalog(s|ed)?|analyz(e|ed|es|ing|er)|gray|canceled|canceling|traveled|traveling|"
    r"modeling|modeled|labeled|labeling|signaled|signaling|fueled|"
    r"(organi|recogni|reali|apologi|emphasi|summari|minimi|maximi|prioriti|categori|memori|criti|speciali|"
    r"customi|visuali|utili|vectori|paralleli|seriali|synchroni|initiali|normali|amorti|randomi|"
    r"characteri)z(e|ed|es|ing|ation|ations|er|ers)|"
    r"defense|offense|"
    r"optimis(e|ed|es|ing|ation|ations|er|ers))\b", re.I)
# The machine and the reader's times (STYLE.md, Numbers).
MACHINE = re.compile(r"\b(the author[’']s (Mac|machine|laptop|computer)|my (Mac|laptop|machine))\b", re.I)
PROMISE = re.compile(r"\byou(r run)? (will|should|ought to) (see|get|measure|read)\b[^.]{0,40}?\b\d[\d.,]*\s?(ns|µs|us|ms)\b",
                     re.I)

# This machine's login name and host name (STYLE.md: never in text, results or PDFs).
_ME = [n for n in {getpass.getuser(), socket.gethostname().split(".")[0]} if n and len(n) >= 3]
ME = re.compile(r"\b(" + "|".join(map(re.escape, _ME)) + r")\b", re.I) if _ME else None
CLAIMS = re.compile(r"\bCI\b|GitHub Actions|\bworkflows?\b|\bWindows\b|\bWSL2?\b|\bDocker\b")
# "Windows was not tried" is the opposite of a claim.
NOT_TRIED = re.compile(r"\bnot tried\b|\bnot (been )?(run|tested)\b", re.I)
HOME = re.compile(r"/U[s]ers/|/home/")
EMDASH = "—"
TIMES_X = re.compile(r"\b\d[\d,.]*\s?x\s?\d")        # "3 x 4": write "3 × 4"
ENV_SH = re.compile(r"(^|\s)(\.|source)\s+\S*env\.sh\b")  # a reader's prompt sources env.sh
# a short equation with ordinary spaces: "x = 3", "3 × 4", "[x] = 7" (--final)
SHORT_EQ = re.compile(r"(?<![\w \])])([\w\[\]]{1,5}) ([=×]) ([\w\[\]]{1,5})(?![\w \[(])")
MARKER = "<!-- LINUX-VERIFY"
FINAL = False   # --final: the Linux verifier has replaced the marker
# a backticked path in the header: has a slash or ends in a file extension
PATH = re.compile(r"`([^`\s]*/[^`]*|[^`\s]+\.[A-Za-z]{1,5})`")
LISTING = re.compile(r"^`([^`\s]+)`:\s*$")   # "`brisk/src/meter.rs`:" above a listing (check-listings.py)


def load_terms():
    """{chapter: [(term, regex), ...]} from TERMS.md's tables."""
    terms, ch = {}, None
    path = os.path.join(ROOT, "TERMS.md")
    if not os.path.exists(path):
        print("note: no TERMS.md yet; the ladder (later-chapter terms) is not checked", file=sys.stderr)
        return terms
    for line in open(path, encoding="utf-8"):
        m = re.match(r"^## Chapter (\d+)\b", line)
        if m:
            ch = int(m.group(1))
            continue
        if ch is None or not line.startswith("|") or line.startswith("|---"):
            continue
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", line.strip())[1:-1]]
        if len(cells) < 3 or cells[0] == "Term":
            continue
        # | Term | Chapter | Plain definition | Where | Check |: the Check regex is the last cell
        check = cells[-1].strip("`").replace("\\|", "|")
        if check:
            terms.setdefault(ch, []).append((cells[0], re.compile(check, re.I)))
    return terms


def prose_lines(lines):
    """(line number, text, in_code, listing) for every line; listing is True inside a named listing."""
    code = listing = False
    prev = ""
    for i, line in enumerate(lines, 1):
        if line.startswith("```"):
            if not code:
                listing = bool(LISTING.match(prev))
            code = not code
            yield i, line, True, listing
            if not code:
                listing = False
            prev = ""
            continue
        yield i, line, code, listing
        if line.strip() and not code:
            prev = line


def strip_inline_code(s):
    return re.sub(r"`[^`]*`", "", s)


def strip_links(s):
    """Link targets and bare URLs carry their own spelling."""
    s = re.sub(r"\]\([^)]*\)", "]", s)
    return re.sub(r"https?://\S+", "", s)


def check_tested_on(name, lines):
    """'Tested on:' then a blank line, then '- ' items; the list ends with the
    LINUX-VERIFY marker until the Linux verifier replaces it (STYLE.md)."""
    at = [i for i, l in enumerate(lines) if l.startswith("Tested on")]
    if not at:
        return [f"{name}: no 'Tested on:' list"]
    i = at[0]
    if i + 1 >= len(lines) or lines[i + 1].strip():
        return [f"{name}:{i + 1}: no blank line after 'Tested on:' (the build flattens the list)"]
    items, j = [], i + 2
    while j < len(lines) and (lines[j].startswith(("- ", "  ")) or lines[j].startswith(MARKER)):
        items.append(lines[j])
        j += 1
    if not any(l.startswith("- ") for l in items):
        return [f"{name}:{i + 1}: 'Tested on:' is not followed by a '- ' list"]
    verified = any(l.startswith("- Linux:") for l in items)   # the Linux verifier replaced the marker
    if not FINAL and not verified and not items[-1].startswith(MARKER):
        return [f"{name}:{i + 1}: the 'Tested on' list must end with the line {MARKER} -->"]
    return []


def check_quiz(name, n):
    """The chapter's question bank: code/quiz/chNN.txt with QUIZ_MIN to QUIZ_MAX questions, each with an id, an
    ask, an answer and an accept line (the full parser is brisk's own: `brisk quiz chNN --list`); no time as a
    numeric answer (TUTOR.md: a time never appears in a bank)."""
    path = os.path.join(ROOT, "code", "quiz", f"ch{n:02d}.txt")
    if not os.path.exists(path):
        return [f"{name}: no question bank code/quiz/ch{n:02d}.txt (code/quiz/README.md)"]
    text = "\n".join(l for l in open(path, encoding="utf-8").read().split("\n") if not l.lstrip().startswith("#"))
    blocks = [b for b in re.split(r"\n\s*\n", text) if b.strip()]
    problems = []
    for b in blocks:
        keys = {m.group(1).lower() for m in re.finditer(r"^(\w+):", b, re.M)}
        missing = {"id", "ask", "answer", "accept"} - keys
        first = b.strip().split("\n")[0][:40]
        if missing:
            problems.append(f"code/quiz/ch{n:02d}.txt: the question starting {first!r} has no " + ", ".join(sorted(missing)))
        m = re.search(r"^id:\s*(\S+)", b, re.M)
        if m and not m.group(1).startswith(f"ch{n:02d}-"):
            problems.append(f"code/quiz/ch{n:02d}.txt: id {m.group(1)} does not start with ch{n:02d}-")
        ans = re.search(r"^answer:(.*(?:\n[ \t].*)*)", b, re.M)
        if re.search(r"^accept:\s*number\b", b, re.M) and ans and \
                re.match(r"\s*[\d.,]+\s?(ns|µs|us|ms|nanoseconds?|microseconds?|milliseconds?)\b", ans.group(1)):
            problems.append(f"code/quiz/ch{n:02d}.txt: {first!r} asks for a time; a time never appears in a bank "
                            f"(ask for a count, a size or a ratio)")
    if not QUIZ_MIN <= len(blocks) <= QUIZ_MAX:
        problems.append(f"code/quiz/ch{n:02d}.txt: {len(blocks)} questions (want {QUIZ_MIN} to {QUIZ_MAX})")
    return problems


def check_rust_then_java(name, n, lines):
    """Every numbered chapter has a '## N.k' section whose title names Java, after its first section."""
    secs = [(i, l) for i, l in enumerate(lines, 1) if re.match(rf"^## {n}\.\d+\b", l)]
    java = [i for i, l in secs if re.search(r"\bJava\b|\bJVM\b", l)]
    if not java:
        return [f"{name}: no '## {n}.k ... Java' section (STYLE.md, Rust first, then Java)"]
    if secs and java[0] == secs[0][0]:
        return [f"{name}:{java[0]}: the chapter opens with Java; Rust comes first (STYLE.md)"]
    return []


def check(path, terms):
    name = os.path.basename(path)
    m = re.match(r"ch(\d\d)-", name)
    n = int(m.group(1)) if m else None
    lines = open(path, encoding="utf-8").read().split("\n")
    last = max((i for i, l in enumerate(lines, 1) if l.strip()), default=0)
    problems, prompts = [], 0
    in_deeper = in_box = False
    deeper_boxes = guesses = curious_boxes = linux_boxes = 0
    field_open = None        # (line, has_link) of the From the field box being read
    later = [(c, t, rx) for c, lst in terms.items() if n and c > n for t, rx in lst]
    for i, line, code, listing in prose_lines(lines):
        where = f"{name}:{i}"
        if HOME.search(line):
            problems.append(f"{where}: home path")
        if ME and ME.search(line):
            problems.append(f"{where}: this machine's login or host name")
        if EMDASH in line:
            problems.append(f"{where}: em dash")
        if code:
            if line.startswith("$ "):
                prompts += 1
                cmd = line.split("$ ", 1)[1]
                if re.match(r"sudo\b", cmd):
                    problems.append(f"{where}: 'sudo' at a prompt: the Mac needs none; a Linux apt line is shown "
                                    f"without a prompt (STYLE.md)")
                if ENV_SH.search(line[2:]):
                    problems.append(f"{where}: a reader's command sources env.sh; give the tool's full path "
                                    f"(WRITERS.md, Commands in the text)")
            continue
        text = strip_inline_code(line)
        for w in BANNED.finditer(text):
            problems.append(f"{where}: banned word {w.group(0)!r}")
        # quotation blockquotes and double-quoted words may keep their own words; the boxes may not
        if line.startswith(">"):
            in_box = in_box or bool(BOX.match(line))   # a box lasts until the first line without ">"
        else:
            in_box = False
        if not line.startswith(">") or in_box:
            for w in EMPTY.finditer(QUOTED.sub("", text)):
                problems.append(f"{where}: no empty emphasis: {w.group(0)!r} (STYLE.md: state the fact instead)")
            for w in MACHINE.finditer(QUOTED.sub("", text)):
                problems.append(f"{where}: {w.group(0)!r}: the book's runs are on \"an M4 Pro Mac\" (STYLE.md, "
                                f"Numbers)")
            for w in PROMISE.finditer(QUOTED.sub("", text)):
                problems.append(f"{where}: {w.group(0)!r}: never promise the reader a time; say the shape or the "
                                f"ratio (STYLE.md, Numbers)")
        unquoted = QUOTED.sub("", strip_links(text))
        if not (line.startswith(">") and not in_box):
            for w in AMERICAN.finditer(unquoted):
                problems.append(f"{where}: {w.group(0)!r}: British spelling (STYLE.md, Language; optimize keeps "
                                f"its z)")
        # the boxes
        if line.startswith(">"):
            if CURIOUS.match(line):
                curious_boxes += 1
            if DEEPER.match(line):
                deeper_boxes += 1
            if GUESS.match(line):
                guesses += 1
            if LINUX.match(line):
                linux_boxes += 1
            elif LINUX_LOOSE.match(line):
                problems.append(f"{where}: write the box as '> **On Linux (optional).**'")
            if FIELD.match(line):
                field_open = [i, False]
            in_deeper = in_deeper or bool(DEEPER.match(line))
            if field_open and re.search(r"\]\(https://", line):
                field_open[1] = True
        else:
            if field_open and not field_open[1]:
                problems.append(f"{name}:{field_open[0]}: a From the field box without a link to its primary "
                                f"source ([LMAX, May 2011](https://...))")
            field_open = None
            in_deeper = False
        if not in_deeper:
            for w in EARLIER.finditer(text):
                problems.append(f"{where}: {w.group(0)!r}: an earlier book only inside a "
                                f"'> **Go deeper (optional).**' box (STYLE.md, Self-contained)")
        for w in NAMES.finditer(QUOTED.sub("", text)):
            problems.append(f"{where}: {w.group(0)!r}: the names rule (STYLE.md, The names)")
        for w in TIMES_X.finditer(text):
            problems.append(f"{where}: {w.group(0)!r}: times is ×, never x")
        if FINAL:
            for w in SHORT_EQ.finditer(re.sub(r"\]\([^)]*\)", "]", text)):
                problems.append(f"{where}: short equation {w.group(0)!r} with ordinary spaces "
                                f"(use U+00A0 so the PDF keeps it on one line)")
        for w in CLAIMS.finditer(text if not NOT_TRIED.search(text) else ""):
            problems.append(f"{where}: CI/Windows claim {w.group(0)!r}")
        if i == last:
            continue  # the one-line bridge may name the next idea
        # terms are checked in inline code too ("`black_box`"), but not inside link targets
        text = re.sub(r"\]\([^)]*\)", "]", line)
        for c, t, rx in later:
            hit = rx.search(text)
            if hit:
                problems.append(f"{where}: {hit.group(0)!r} is taught in chapter {c} ({t}); "
                                f"only the final bridge line may name it")
    if field_open and not field_open[1]:
        problems.append(f"{name}:{field_open[0]}: a From the field box without a link to its primary source")
    # the header: after the title, before the first section
    top = next((i for i, l in enumerate(lines) if l.startswith("## ")), len(lines))
    header = lines[1:top]
    for i, line in enumerate(header, 2):
        if re.match(r"\s*(\*\*)?Prerequisites:", line):
            problems.append(f"{name}:{i}: 'Prerequisites:' header line (use **What you need:** and "
                            f"**Where the code is.**, STYLE.md)")
        if re.search(r"https?://github\.com|\]\(https?://", line):
            problems.append(f"{name}:{i}: repository address typed out; write [text]({{{{REPO}}}})")
    htext = "\n".join(header)
    if n and not re.search(r"\*\*What you need:\*\*", htext):
        problems.append(f"{name}: no '**What you need:**' paragraph in the header")
    if n and "]({{REPO}})" not in htext:
        problems.append(f"{name}: the header has no [the book's repository]({{{{REPO}}}}) link")
    if n and f"git checkout ch{n:02d}" not in htext:
        problems.append(f"{name}: the header does not say `git checkout ch{n:02d}`")
    paths = [p for l in header for p in PATH.findall(l)]
    if len(paths) > 2:
        problems.append(f"{name}: {len(paths)} backticked paths in the header (at most 2): " + ", ".join(paths[:5]))
    if deeper_boxes > 1:
        problems.append(f"{name}: {deeper_boxes} 'Go deeper (optional)' boxes (at most one a chapter)")
    if curious_boxes > MAX_CURIOUS:
        problems.append(f"{name}: {curious_boxes} 'For the curious' boxes (at most {MAX_CURIOUS} a chapter)")
    if linux_boxes > MAX_LINUX:
        problems.append(f"{name}: {linux_boxes} 'On Linux (optional)' boxes (at most {MAX_LINUX} a chapter)")
    if n:
        problems += check_tested_on(name, lines)
        problems += check_rust_then_java(name, n, lines)
        if not os.path.exists(os.path.join(ROOT, "code", "brisk", "examples", f"ch{n:02d}_byhand.rs")):
            problems.append(f"{name}: no code/brisk/examples/ch{n:02d}_byhand.rs recomputing the by-hand numbers")
        if not MIN_GUESS <= guesses <= MAX_GUESS:
            problems.append(f"{name}: {guesses} '> **Guess first.**' box(es) (want {MIN_GUESS} to {MAX_GUESS})")
        problems += check_quiz(name, n)
        if not re.search(r"running table", "\n".join(lines), re.I):
            problems.append(f"{name}: no running table: each chapter ends with its measured row (STYLE.md, "
                            f"The promise)")
    if FINAL and any(MARKER in l for l in lines):
        problems.append(f"{name}: {MARKER} --> marker still there (VERIFY.md: replace it with the Linux line)")
    if prompts > MAX_PROMPTS:
        problems.append(f"{name}: {prompts} host '$ ' prompts (at most {MAX_PROMPTS})")
    if n and not re.search(r"^## \d+\.\d+ What we learned", "\n".join(lines), re.M):
        problems.append(f"{name}: no '## N.k What we learned' section")
    return problems, prompts


def main():
    global FINAL
    args = sys.argv[1:]
    if "--final" in args:
        FINAL = True
        args.remove("--final")
    files = args or sorted(glob.glob(os.path.join(ROOT, "ch[0-9][0-9]-*.md")))
    terms = load_terms()
    total = 0
    for f in files:
        problems, prompts = check(f, terms)
        for p in problems:
            print(p)
        print(f"{os.path.basename(f)}: {prompts} prompt(s), {len(problems)} problem(s)")
        total += len(problems)
    print(f"{len(files)} chapter(s), {total} problem(s)")
    sys.exit(1 if total else 0)


if __name__ == "__main__":
    main()
