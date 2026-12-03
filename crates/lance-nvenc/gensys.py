import os
import re
import shutil
import subprocess
import sys
import tempfile

if len(sys.argv) == 4:
    headerPath, outPath, vcvars = [os.path.abspath(a) for a in sys.argv[1:4]]
    work = tempfile.mkdtemp(prefix="nvgen")
    os.makedirs(os.path.join(work, "stub"))
    open(os.path.join(work, "stub", "stdlib.h"), "w").close()
    headerDir = os.path.dirname(headerPath)
    def msvc(command):
        bat = os.path.join(work, "run.bat")
        open(bat, "w").write("@echo off\ncall \"%s\" >nul\ncd /d \"%s\"\n%s\n" % (vcvars, work, command))
        subprocess.run(["cmd.exe", "/c", bat], check=True)
    msvc("cl /nologo /EP /X /U_WIN32 /I stub /I \"%s\" \"%s\" > pre.i" % (headerDir, headerPath))
    me = os.path.abspath(__file__)
    pre, layoutC, layoutTxt = os.path.join(work, "pre.i"), os.path.join(work, "layout.c"), os.path.join(work, "layout.txt")
    subprocess.run([sys.executable, "-I", me, pre, headerPath, outPath, layoutC, "-"], check=True)
    msvc("cl /nologo /W3 /I \"%s\" layout.c /Fe:layout.exe > cl.log && .\\layout.exe > layout.txt" % headerDir)
    subprocess.run([sys.executable, "-I", me, pre, headerPath, outPath, layoutC, layoutTxt], check=True)
    shutil.rmtree(work, ignore_errors=True)
    print("wrote", outPath)
    sys.exit(0)

preFile, headerFile, outRs, outC, layoutFile = sys.argv[1:6]
text = open(preFile, encoding="utf-8", errors="replace").read()
header = open(headerFile, encoding="utf-8").read()

tokRe = re.compile(r'\s+|"(?:\\.|[^"\\])*"|0[xX][0-9a-fA-F]+[uUlL]*|\d+[uUlL]*|[A-Za-z_]\w*|<<|>>|.', re.S)
tokens = [t for t in tokRe.findall(text) if not t.isspace()]

intTypes = {"int8_t": ("i8", 1, True), "uint8_t": ("u8", 1, False), "int16_t": ("i16", 2, True), "uint16_t": ("u16", 2, False), "int32_t": ("i32", 4, True), "uint32_t": ("u32", 4, False), "int64_t": ("i64", 8, True), "uint64_t": ("u64", 8, False), "int": ("i32", 4, True), "unsigned int": ("u32", 4, False), "unsigned": ("u32", 4, False), "char": ("::core::ffi::c_char", 1, True), "unsigned char": ("u8", 1, False), "signed char": ("i8", 1, True), "short": ("i16", 2, True), "unsigned short": ("u16", 2, False), "float": ("f32", 4, True), "double": ("f64", 8, True), "void": ("::core::ffi::c_void", 0, False), "size_t": ("usize", 8, False)}
rustKeywords = {"type", "ref", "match", "in", "mod", "fn", "impl", "loop", "move", "self", "super", "use", "where", "yield", "box", "crate", "dyn", "async", "await", "abstract", "final", "override", "priv", "virtual", "macro", "struct", "enum", "trait", "true", "false", "let", "const", "static", "mut", "pub", "return", "break", "continue", "else", "for", "if", "while", "as", "extern", "unsafe"}

enumValues = {}
enumTypes = set()
aliases = {}
items = []
pos = 0

def peek(k=0):
    return tokens[pos + k] if pos + k < len(tokens) else None

def take(expected=None):
    global pos
    t = tokens[pos]
    if expected is not None and t != expected:
        raise SystemExit("expected %r got %r at %d: %s" % (expected, t, pos, " ".join(tokens[pos - 10:pos + 10])))
    pos += 1
    return t

def skipBalanced(openTok, closeTok):
    depth = 0
    while True:
        t = take()
        if t == openTok:
            depth += 1
        elif t == closeTok:
            depth -= 1
            if depth == 0:
                return

def cInt(t):
    t = t.rstrip("uUlL")
    return int(t, 16) if t.lower().startswith("0x") else int(t)

def evalExpr(toks):
    out = []
    for t in toks:
        if re.match(r"^(0[xX][0-9a-fA-F]+|\d+)[uUlL]*$", t):
            out.append(str(cInt(t)))
        elif t in enumValues:
            out.append(str(enumValues[t]))
        elif t in ("|", "&", "<<", ">>", "+", "-", "(", ")", "~", "*"):
            out.append(t)
        elif t in ("uint32_t", "int32_t", "unsigned", "int"):
            pass
        else:
            raise SystemExit("cannot evaluate token %r in %r" % (t, toks))
    return eval(" ".join(out))

def rustType(baseToks, ptrs, constBase):
    base = " ".join(t for t in baseToks if t not in ("struct", "union", "enum", "const", "volatile"))
    if base in intTypes:
        rt = intTypes[base][0]
    else:
        rt = base
    for i in range(ptrs):
        rt = ("*const " if (constBase and i == 0) else "*mut ") + rt
    return rt

def typeInfo(baseToks):
    base = " ".join(t for t in baseToks if t not in ("struct", "union", "enum", "const", "volatile"))
    if base in intTypes:
        return intTypes[base]
    if base in enumTypes:
        return ("i32", 4, True)
    if base in aliases and aliases[base] in intTypes:
        return intTypes[aliases[base]]
    return (base, None, False)

def parseDecl(toks):
    i = len(toks) - 1
    bits = None
    if ":" in toks:
        c = toks.index(":")
        bits = evalExpr(toks[c + 1:])
        toks = toks[:c]
    dims = []
    while toks and toks[-1] == "]":
        o = len(toks) - 1 - toks[::-1].index("[")
        dims.insert(0, evalExpr(toks[o + 1:-1]))
        toks = toks[:o]
    name = toks[-1]
    rest = toks[:-1]
    ptrs = rest.count("*")
    constBase = "const" in rest
    base = [t for t in rest if t != "*"]
    return name, base, ptrs, constBase, dims, bits

def splitDecls(toks):
    parts, cur, depth = [], [], 0
    for t in toks:
        if t in "([":
            depth += 1
        elif t in ")]":
            depth -= 1
        if t == "," and depth == 0:
            parts.append(cur)
            cur = []
        else:
            cur.append(t)
    parts.append(cur)
    return parts

def parseBody():
    take("{")
    members = []
    while peek() != "}":
        decl = []
        while peek() != ";":
            decl.append(take())
        take(";")
        decl = [t for t in decl if t not in ("NV_ENC_DEPRECATED",)]
        parts = splitDecls(decl)
        first = parseDecl(parts[0])
        members.append(first)
        for p in parts[1:]:
            n = parseDecl(first[1] + p)
            members.append(n)
    take("}")
    return members

def parseEnum():
    take("enum")
    tag = take() if peek() != "{" else None
    take("{")
    value = -1
    while peek() != "}":
        name = take()
        if peek() == "=":
            take("=")
            expr = []
            depth = 0
            while not (depth == 0 and peek() in (",", "}")):
                t = take()
                if t == "(":
                    depth += 1
                elif t == ")":
                    depth -= 1
                expr.append(t)
            value = evalExpr(expr)
        else:
            value += 1
        enumValues[name] = value
        items.append(("enumconst", name, value))
        if peek() == ",":
            take(",")
    take("}")
    names = []
    while peek() != ";":
        t = take()
        if t not in (",", "*"):
            names.append(t)
    take(";")
    for n in [tag] + names if tag else names:
        if n:
            enumTypes.add(n)
    items.append(("enum", tag, names))

def parseRecord(kind):
    take(kind)
    tag = take() if peek() != "{" else None
    if peek() != "{":
        rest = []
        while peek() != ";":
            rest.append(take())
        take(";")
        items.append(("alias", rest[-1], [tag], rest.count("*")))
        return
    members = parseBody()
    names = []
    ptrNames = []
    while peek() != ";":
        t = take()
        if t == ",":
            continue
        if t == "*":
            ptrNames.append(take())
            continue
        names.append(t)
    take(";")
    items.append((kind, names[0], tag, members, names[1:], ptrNames))

def parseTypedef():
    take("typedef")
    if peek() == "enum":
        parseEnum()
        return
    if peek() in ("struct", "union"):
        parseRecord(peek())
        return
    decl = []
    while peek() != ";":
        decl.append(take())
    take(";")
    if "(" in decl and decl[decl.index("(") + 1:decl.index("(") + 3].count("*") >= 1:
        o = decl.index("(")
        ret = decl[:o]
        c = decl.index(")", o)
        inner = [t for t in decl[o + 1:c] if t not in ("*", "__stdcall", "NVENCAPI")]
        name = inner[0]
        params = decl[c + 2:len(decl) - 1]
        ps = []
        if params and params != ["void"]:
            for p in splitDecls(params):
                pn, pb, pp, pc, pd, _ = parseDecl(p)
                ps.append((pn, rustType(pb, pp + len(pd), pc)))
        rptr = ret.count("*")
        rbase = [t for t in ret if t != "*"]
        items.append(("fnptr", name, rustType(rbase, rptr, "const" in rbase), ps))
        return
    name = decl[-1]
    base = [t for t in decl[:-1] if t != "*"]
    if name in intTypes:
        return
    aliases[name] = " ".join(base)
    items.append(("alias", name, base, decl[:-1].count("*")))

guids = []
while pos < len(tokens):
    t = peek()
    if t == "typedef":
        parseTypedef()
    elif t == "static" and peek(1) == "const" and peek(2) == "GUID":
        take(); take(); take()
        name = take()
        take("=")
        vals = []
        while peek() != ";":
            v = take()
            if re.match(r"^(0[xX][0-9a-fA-F]+|\d+)", v):
                vals.append(cInt(v))
        take(";")
        guids.append((name, vals))
    elif t in ("extern",) and peek(1) == '"C"':
        take(); take(); take("{")
    elif t == "}":
        take()
    else:
        while peek() != ";":
            if peek() == "{":
                skipBalanced("{", "}")
            else:
                take()
        take(";")

major = int(re.search(r"#define NVENCAPI_MAJOR_VERSION (\d+)", header).group(1))
minor = int(re.search(r"#define NVENCAPI_MINOR_VERSION (\d+)", header).group(1))
apiVersion = major | (minor << 24)

def structVersion(v):
    return (apiVersion | (v << 16) | (0x7 << 28)) & 0xFFFFFFFF

out = []
rsLines = []
w = rsLines.append
w("pub const NVENCAPI_MAJOR_VERSION: u32 = %d;" % major)
w("pub const NVENCAPI_MINOR_VERSION: u32 = %d;" % minor)
w("pub const NVENCAPI_VERSION: u32 = 0x%08X;" % apiVersion)
for m in re.finditer(r"#define\s+(\w+)\s+(0[xX][0-9a-fA-F]+|\d+)\s*$", header, re.M):
    if m.group(1) in ("NVENCAPI_MAJOR_VERSION", "NVENCAPI_MINOR_VERSION"):
        continue
    w("pub const %s: u32 = %s;" % (m.group(1), m.group(2)))
for m in re.finditer(r"#define\s+(\w+_VER)\s+(.+)", header):
    name, body = m.group(1), m.group(2).strip()
    sm = re.fullmatch(r"\(?\s*NVENCAPI_STRUCT_VERSION\((\d+)\)\s*(\|\s*\(\s*1u\s*<<\s*31\s*\))?\s*\)?", body)
    if not sm:
        raise SystemExit("unparsed version macro: %s %s" % (name, body))
    v = structVersion(int(sm.group(1)))
    if sm.group(2):
        v |= 1 << 31
    w("pub const %s: u32 = 0x%08X;" % (name, v))
w("")

records = []
bitfieldNames = {}
for it in items:
    kind = it[0]
    if kind == "enumconst":
        _, name, value = it
        v = value if value < 2 ** 31 else value - 2 ** 32
        enumOf = None
        rsLines.append(("ENUMCONST", name, v))
    elif kind == "enum":
        _, tag, names = it
        primary = names[0] if names else tag
        for i, rl in enumerate(rsLines):
            if isinstance(rl, tuple) and rl[0] == "ENUMCONST":
                rsLines[i] = "pub const %s: %s = %d;" % (rl[1], primary, rl[2])
        w("pub type %s = i32;" % primary)
        if tag and tag != primary:
            w("pub type %s = %s;" % (tag, primary))
        for n in names[1:]:
            w("pub type %s = %s;" % (n, primary))
    elif kind == "alias":
        _, name, base, ptrs = it
        if name == "GUID" or name in [r[1] for r in records]:
            continue
        w("pub type %s = %s;" % (name, rustType(base, ptrs, False)))
    elif kind == "fnptr":
        _, name, ret, ps = it
        args = ", ".join("%s: %s" % (("r#" + n) if n in rustKeywords else n, t) for n, t in ps)
        w("pub type %s = ::core::option::Option<unsafe extern \"system\" fn(%s) -> %s>;" % (name, args, ret))
    elif kind in ("struct", "union"):
        _, name, tag, members, more, ptrNames = it
        records.append((kind, name, members))
        fields = []
        methods = []
        unit = None
        unitIndex = 0
        for (mname, base, ptrs, constBase, dims, bits) in members:
            rt = rustType(base, ptrs, constBase)
            for d in reversed(dims):
                rt = "[%s; %d]" % (rt, d)
            fname = ("r#" + mname) if mname in rustKeywords else mname
            if bits is not None:
                info = typeInfo(base)
                size = info[1]
                signed = info[2]
                if size is None:
                    raise SystemExit("unknown bitfield type %r" % base)
                if unit is None or unit["size"] != size or unit["used"] + bits > size * 8:
                    unitIndex += 1
                    storage = {1: "u8", 2: "u16", 4: "u32", 8: "u64"}[size]
                    unit = {"size": size, "used": 0, "name": "_bitfield_%d" % unitIndex, "storage": storage}
                    fields.append("    pub %s: %s," % (unit["name"], storage))
                off = unit["used"]
                unit["used"] += bits
                mask = (1 << bits) - 1
                st = unit["storage"]
                sty = {"u8": "i8", "u16": "i16", "u32": "i32", "u64": "i64"}[st] if signed else st
                if signed:
                    shl = size * 8 - off - bits
                    shr = size * 8 - bits
                    methods.append("    #[inline] pub fn %s(&self) -> %s { ((self.%s << %d) as %s) >> %d }" % (mname, sty, unit["name"], shl, sty, shr))
                else:
                    methods.append("    #[inline] pub fn %s(&self) -> %s { (self.%s >> %d) & 0x%X }" % (mname, sty, unit["name"], off, mask))
                methods.append("    #[inline] pub fn set_%s(&mut self, v: %s) { self.%s = (self.%s & !(0x%X << %d)) | (((v as %s) & 0x%X) << %d); }" % (mname, sty, unit["name"], unit["name"], mask, off, st, mask, off))
                bitfieldNames.setdefault(name, []).append(mname)
            else:
                unit = None
                fields.append("    pub %s: %s," % (fname, rt))
        w("#[repr(C)]")
        w("#[derive(Copy, Clone)]")
        w("pub %s %s {" % (kind, name))
        for f in fields:
            w(f)
        w("}")
        if methods:
            w("impl %s {" % name)
            for m in methods:
                w(m)
            w("}")
        if tag and tag != name:
            w("pub type %s = %s;" % (tag, name))
        for n in more:
            w("pub type %s = %s;" % (n, name))
        for n in ptrNames:
            w("pub type %s = *mut %s;" % (n, name))

for name, vals in guids:
    d4 = ", ".join("0x%02X" % b for b in vals[3:11])
    w("pub const %s: GUID = GUID { Data1: 0x%08X, Data2: 0x%04X, Data3: 0x%04X, Data4: [%s] };" % (name, vals[0], vals[1], vals[2], d4))
w("pub type PNVENCODEAPICREATEINSTANCE = unsafe extern \"system\" fn(functionList: *mut NV_ENCODE_API_FUNCTION_LIST) -> NVENCSTATUS;")
w("pub type PNVENCODEAPIGETMAXSUPPORTEDVERSION = unsafe extern \"system\" fn(version: *mut u32) -> NVENCSTATUS;")

c = []
c.append("#include <stdio.h>")
c.append("#include <stddef.h>")
c.append("#include <string.h>")
c.append("#include \"nvEncodeAPI.h\"")
c.append("static int firstBit(const unsigned char* p, size_t n) { for (size_t i = 0; i < n * 8; i++) if (p[i / 8] & (1 << (i % 8))) return (int)i; return -1; }")
c.append("static int popBits(const unsigned char* p, size_t n) { int c = 0; for (size_t i = 0; i < n * 8; i++) if (p[i / 8] & (1 << (i % 8))) c++; return c; }")
c.append("int main(void) {")
for kind, name, members in records:
    c.append("    printf(\"S %s %%zu %%zu\\n\", sizeof(%s), (size_t)__alignof(%s));" % (name, name, name))
    if kind == "struct":
        for (mname, base, ptrs, constBase, dims, bits) in members:
            if bits is None:
                c.append("    printf(\"F %s %s %%zu\\n\", offsetof(%s, %s));" % (name, mname, name, mname))
            else:
                c.append("    { %s s; memset(&s, 0, sizeof s); s.%s = 1; int b = firstBit((const unsigned char*)&s, sizeof s); memset(&s, 0, sizeof s); s.%s = -1; printf(\"B %s %s %%d %%d\\n\", b, popBits((const unsigned char*)&s, sizeof s)); }" % (name, mname, mname, name, mname))
c.append("    return 0;")
c.append("}")
open(outC, "w", encoding="utf-8").write("\n".join(c) + "\n")

if layoutFile != "-":
    sizes = {}
    offsets = []
    bitChecks = []
    for line in open(layoutFile, encoding="utf-8"):
        p = line.split()
        if not p:
            continue
        if p[0] == "S":
            sizes[p[1]] = (int(p[2]), int(p[3]))
        elif p[0] == "F":
            offsets.append((p[1], p[2], int(p[3])))
        elif p[0] == "B":
            bitChecks.append((p[1], p[2], int(p[3]), int(p[4])))
    w("")
    w("const _: () = {")
    for kind, name, members in records:
        s, a = sizes[name]
        w("    assert!(::core::mem::size_of::<%s>() == %d);" % (name, s))
        w("    assert!(::core::mem::align_of::<%s>() == %d);" % (name, a))
    for name, field, off in offsets:
        f = ("r#" + field) if field in rustKeywords else field
        w("    assert!(::core::mem::offset_of!(%s, %s) == %d);" % (name, f, off))
    w("};")
    w("")
    w("#[cfg(test)]")
    w("mod bitfieldLayout {")
    w("    use super::*;")
    w("    fn bits<T>(v: &T) -> (i32, i32) { let p = unsafe { ::core::slice::from_raw_parts(v as *const T as *const u8, ::core::mem::size_of::<T>()) }; let mut first = -1; let mut count = 0; for i in 0..p.len() * 8 { if p[i / 8] & (1 << (i % 8)) != 0 { if first < 0 { first = i as i32; } count += 1; } } (first, count) }")
    w("    #[test]")
    w("    fn matchesMsvc() {")
    for name, field, first, width in bitChecks:
        w("        { let mut s: %s = unsafe { ::core::mem::zeroed() }; s.set_%s(1); let a = bits(&s).0; let mut s: %s = unsafe { ::core::mem::zeroed() }; s.set_%s(!0); assert_eq!((a, bits(&s).1), (%d, %d), \"%s.%s\"); }" % (name, field, name, field, first, width, name, field))
    w("    }")
    w("}")

noticeLines = [l.strip().lstrip("/*").strip() for l in header.split("*/", 1)[0].splitlines()]
noticeLines = [l for l in noticeLines if l]
pre = []
for l in noticeLines:
    pre.append("// " + l)
pre.append("")
pre.append("#![allow(dead_code, non_camel_case_types, non_snake_case, non_upper_case_globals, clippy::all)]")
pre.append("")
open(outRs, "w", encoding="utf-8", newline="\n").write("\n".join(pre) + "\n" + "\n".join(l for l in rsLines if isinstance(l, str)) + "\n")
print("records", len(records), "guids", len(guids), "enumconsts", len(enumValues), "fnptrs", sum(1 for i in items if i[0] == "fnptr"))
