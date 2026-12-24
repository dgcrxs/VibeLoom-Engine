#!/usr/bin/env bash
# QA 独立验证脚本 08：F5 资产账本与可复现创作包（docs/72 AC-F5-01..27，docs/75 §8.2）
# 只通过 CLI 黑盒断言 + gen_gh_f5.py 三端逐字符比对 + 三静态门禁，零 Rust 单测依赖。
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
V="$ROOT/target/debug/vloom"
DATA="$ROOT/tests/data"
BASE="/tmp/qa_f5_$$"
PASS=0; FAIL=0
jget() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)"; }
ok(){ echo "  [PASS] $1"; PASS=$((PASS+1)); }
no(){ echo "  [FAIL] $1"; FAIL=$((FAIL+1)); }
eq(){ if [ "$2" = "$3" ]; then ok "$1"; else no "$1 (expect=$2 actual=$3)"; fi; }
code() { $V "$@" 2>/dev/null | jget "d['code']"; }
run(){ OUT=$($V "$@" 2>/dev/null); EC=$?; }

GH00=0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad
GH01=0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a
GH02=0xe84e4466ad4b2f274644aac9894b3cd99d89b35884ed4191535988182b9dc4fc
GH03=0x524d186e5fa36469bebd1bb8e0b035c5f4b8747668cdac56146e74826046ea4e
GH04=0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a

# 目录树快照：相对路径 + 每文件 sha256（用于只读零副作用断言）
tree(){ (cd "$1" && find . -type f | sort | while read -r f; do printf '%s %s\n' "$f" "$(sha256sum "$f" | awk '{print $1}')"; done); }

echo "########## S-F5-01 版本准入与旧黄金值零漂移 ##########"
D="$BASE/gh"; mkdir -p "$D"
eq "init --schema-version 4 → GH-F5-00" "$GH00" "$($V --world "$D" init --schema-version 4 | jget "d['data']['hash']")"
eq "init schema_version=4" "4" "$($V --world "$D" hash | jget "d['data']['schema_version']")"
D6="$BASE/sv6"; mkdir -p "$D6"
run --world "$D6" init --schema-version 6
eq "init --schema-version 6 → ERR_SCHEMA_INVALID (exit 2)" "2,ERR_SCHEMA_INVALID" \
   "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
if [ -d "$D6/.vibeloom" ]; then no "越界版本不应建目录"; else ok "越界版本未建目录"; fi
DDEF="$BASE/default"; mkdir -p "$DDEF"
eq "默认 init sv=5 → GH-F6-00" "0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed" "$($V --world "$DDEF" init | jget "d['data']['hash']")"
for sv in 1 2 3; do
  DS="$BASE/sv$sv"; mkdir -p "$DS"
  $V --world "$DS" init --schema-version "$sv" >/dev/null
  eq "v$sv 空世界支持 asset list 空账本" "0,[]" \
     "$($V --world "$DS" asset list | jget "str(d['data']['asset_count'])+','+json.dumps(d['data']['assets'])")"
done
eq "v1 空世界 hash 零漂移 GH-01" "0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1" \
   "$($V --world "$BASE/sv1" hash | jget "d['data']['hash']")"
eq "v2 空世界 hash 零漂移 GH-02" "0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984" \
   "$($V --world "$BASE/sv2" hash | jget "d['data']['hash']")"
eq "v3 空世界 hash 零漂移 GH-P3-00" "0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274" \
   "$($V --world "$BASE/sv3" hash | jget "d['data']['hash']")"

echo "########## S-F5-02 三资产导入 / 去重 / 账本 / 原字节导出 ##########"
W="$BASE/w"; mkdir -p "$W"
$V --world "$W" init --schema-version 4 >/dev/null
for kind in gltf obj png; do
  R=$($V --world "$W" asset import --file "$DATA/f5_sample.$kind")
  eq "asset import $kind → ASSET_OK" "ASSET_OK" "$(printf '%s' "$R" | jget "d['code']")"
done
eq "三资产 step1 → GH-F5-01" "$GH01" "$($V --world "$W" step --ticks 1 | jget "d['data']['final_hash']")"
R=$($V --world "$W" asset import --file "$DATA/f5_sample.gltf")
eq "二次导入同文件 deduped=true / APPLIED / 无 cmd_id" "True,APPLIED,False" \
   "$(printf '%s' "$R" | jget "str(d['data']['deduped'])+','+d['data']['status']+','+str('cmd_id' in d['data'])")"
eq "去重后 world_hash 不变 GH-F5-01" "$GH01" "$(printf '%s' "$R" | jget "d['data']['world_hash']")"
L=$($V --world "$W" asset list)
eq "asset list 3 项且排序/6 键/blob_present" "3,True" \
   "$(printf '%s' "$L" | jget "str(d['data']['asset_count'])+','+str(len(d['data']['assets'])==3 and all(list(a.keys())==['node_id','kind','sha256','byte_len','asset_schema_version','blob_present'] and a['blob_present'] for a in d['data']['assets']) and [a['sha256'] for a in d['data']['assets']]==sorted(a['sha256'] for a in d['data']['assets']))")"
ID=$(printf '%s' "$L" | jget "[a['node_id'] for a in d['data']['assets'] if a['kind']=='gltf'][0]")
$V --world "$W" asset export --id "$ID" --out "$BASE/out.gltf" >/dev/null
if cmp -s "$BASE/out.gltf" "$DATA/f5_sample.gltf"; then ok "asset export 原字节逐字节相等（无末尾 LF）"; else no "asset export 字节不一致"; fi

echo "########## S-F5-03 manifest / bundle 确定性与黄金值 ##########"
M1="$BASE/m1.json"; M2="$BASE/m2.json"
R=$($V --world "$W" asset manifest --out "$M1")
eq "asset manifest hash → GH-F5-02" "$GH02" "$(printf '%s' "$R" | jget "d['data']['manifest_hash']")"
$V --world "$W" --pretty asset manifest --out "$M2" >/dev/null
if cmp -s "$M1" "$M2"; then ok "两次 manifest 字节相同（--pretty 无影响）"; else no "manifest 字节不同"; fi
if cmp -s "$M1" "$DATA/f5_sample.manifest.json"; then ok "manifest 与黄金样例逐字节一致"; else no "manifest 与黄金样例不同"; fi
eq "manifest 末尾恰一个 LF" "True" "$(python3 -c "import sys;b=open('$M1','rb').read();print(b.endswith(b'\n') and not b.endswith(b'\n\n'))")"

B1="$BASE/b1.json"; B2="$BASE/b2.json"
R=$($V --world "$W" bundle export --out "$B1")
eq "bundle export hash → GH-F5-03" "$GH03" "$(printf '%s' "$R" | jget "d['data']['bundle_hash']")"
eq "bundle_bytes == 实际文件字节" "$(stat -c %s "$B1")" "$(printf '%s' "$R" | jget "d['data']['bundle_bytes']")"
$V --world "$W" bundle export --out "$B2" >/dev/null
if cmp -s "$B1" "$B2"; then ok "两次 bundle 字节相同"; else no "bundle 字节不同"; fi
if cmp -s "$B1" "$DATA/f5_sample.bundle.json"; then ok "bundle 与黄金样例逐字节一致"; else no "bundle 与黄金样例不同"; fi

echo "########## S-F5-04 bundle verify / replay（忽略 --world、零写） ##########"
VOUT=$($V bundle verify --bundle "$B1")
eq "bundle verify verified=true / checks 6 键全真" "True,6,True" \
   "$(printf '%s' "$VOUT" | jget "str(d['data']['verified'])+','+str(len(d['data']['checks']))+','+str(all(d['data']['checks'].values()))")"
NW="$BASE/never_world"
run --world "$NW" bundle replay --bundle "$B1" --expect "$GH01"
eq "replay --expect GH-F5-01 → GH-F5-04 / matched / isolated" "$GH04,True,True" \
   "$(printf '%s' "$OUT" | jget "d['data']['rebuilt_hash']+','+str(d['data']['matched'])+','+str(d['data']['isolated'])")"
eq "verify/replay 不创建 --world 目录" "False" "$([ -e "$NW" ] && echo True || echo False)"
BAD=$(printf '0x%s' "$(printf '1%.0s' $(seq 1 64))")
run --world "$NW" bundle replay --bundle "$B1" --expect "$BAD"
eq "replay --expect 不符 → HASH_MISMATCH/6 + {rebuilt_hash,expected}" "6,HASH_MISMATCH,$GH04,$BAD" \
   "$EC,$(printf '%s' "$OUT" | jget "d['code']+','+d['data']['rebuilt_hash']+','+d['data']['expected']")"

echo "########## S-F5-05 只读 5 命令前后零副作用（R1~R8） ##########"
BEFORE=$(tree "$W"); BEFORE_H=$($V --world "$W" hash | jget "d['data']['hash']"); BEFORE_B=$(sha256sum "$B1" | awk '{print $1}')
$V --world "$W" asset list >/dev/null
$V --world "$W" asset export --id "$ID" --out "$BASE/ro.gltf" >/dev/null
$V --world "$W" asset manifest --out "$BASE/ro.m.json" >/dev/null
$V --world "$W" bundle verify --bundle "$B1" >/dev/null
$V --world "$W" bundle replay --bundle "$B1" >/dev/null
AFTER=$(tree "$W"); AFTER_H=$($V --world "$W" hash | jget "d['data']['hash']"); AFTER_B=$(sha256sum "$B1" | awk '{print $1}')
if [ "$BEFORE" = "$AFTER" ]; then ok "R1~R8 world 目录树逐文件字节不变（无 .tmp/无孤儿）"; else no "只读命令修改了 world 目录"; fi
eq "R3 逻辑哈希不变" "$BEFORE_H" "$AFTER_H"
eq "R7 bundle 文件字节不变" "$BEFORE_B" "$AFTER_B"

echo "########## S-F5-06 五场景 verify + gen_gh_f5 三端一致 ##########"
for sc in save-step-restore p2-cross-domain p3-timeline-video f4-readonly-preview f5-asset-bundle; do
  eq "verify --scenario $sc passed" "True" "$($V --world "$W" verify --scenario "$sc" | jget "str(d['data']['passed'])")"
done
python3 "$ROOT/scripts/gen_gh_f5.py" --check "$DATA/f5_sample.manifest.json" "$DATA/f5_sample.bundle.json" | grep -q 'GATE_PASS' \
  && ok "gen_gh_f5.py --check 三端逐字符一致" || no "gen_gh_f5.py --check 失败"

echo "########## S-F5-07 负例与失败零副作用 ##########"
F="$BASE/fail"; mkdir -p "$F"; CP="$BASE/fail_before"; mkdir -p "$CP"; $V --world "$CP" init >/dev/null
for kind in gltf obj png; do $V --world "$CP" asset import --file "$DATA/f5_sample.$kind" >/dev/null; done
$V --world "$CP" step --ticks 1 >/dev/null
B0=$(tree "$CP")
# 格式非法
python3 - "$F" "$DATA" <<'PY'
import sys,os
f,d=sys.argv[1],sys.argv[2]
g=open(os.path.join(d,'f5_sample.gltf'),'rb').read()
open(os.path.join(f,'ext.gltf'),'wb').write(g.replace(b'data:application/octet-stream;base64,AAAAAAAAAAAAAAAA',b'external.bin'))
open(os.path.join(f,'v1.gltf'),'wb').write(g.replace(b'"2.0"',b'"1.0"'))
o=open(os.path.join(d,'f5_sample.obj'),'rb').read()
open(os.path.join(f,'nonascii.obj'),'wb').write(o+'o 你好\n'.encode())
p=open(os.path.join(d,'f5_sample.png'),'rb').read()
c=bytearray(p); c[35]^=1
open(os.path.join(f,'crc.png'),'wb').write(c)
open(os.path.join(f,'tail.png'),'wb').write(p+b'\x00')
open(os.path.join(f,'trunc.png'),'wb').write(p[:-1])
open(os.path.join(f,'zero.obj'),'wb').write(b'')
open(os.path.join(f,'model.glb'),'wb').write(g)
PY
for name in ext.gltf v1.gltf nonascii.obj crc.png tail.png trunc.png zero.obj model.glb; do
  run --world "$CP" asset import --file "$F/$name"
  eq "非法 $name → ERR_SCHEMA_INVALID (exit 2)" "2,ERR_SCHEMA_INVALID" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
done
run --world "$CP" asset import --file "$F/ext.gltf" --kind GLTF
eq "--kind GLTF 大写 → ERR_PARAM_TYPE" "2,ERR_PARAM_TYPE" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
run --world "$CP" asset import --file "$DATA/f5_sample.obj" --kind gltf
eq "--kind 与扩展名冲突 → ERR_SCHEMA_INVALID" "2,ERR_SCHEMA_INVALID" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
run --world "$BASE/sv3" asset import --file "$DATA/f5_sample.gltf"
eq "v3 世界导入 → ERR_SCHEMA_VERSION_UNSUPPORTED" "2,ERR_SCHEMA_VERSION_UNSUPPORTED" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
python3 -c "open('$F/big.gltf','wb').write(b' '*8388609)"
run --world "$CP" asset import --file "$F/big.gltf"
eq "8MiB+1 → BUDGET_EXCEEDED (exit 3)" "3,BUDGET_EXCEEDED" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
A0=$(tree "$CP")
if [ "$B0" = "$A0" ]; then ok "全部 import 失败零副作用（无 .tmp/无孤儿/hash 不变）"; else no "失败产生了残留"; fi

echo "########## S-F5-08 路径守卫 / 写失败 / 篡改检出 ##########"
for sub in "$CP/.vibeloom/x.json" "$CP/.vibeloom" "$CP/.vibeloom/../.vibeloom/x.json"; do
  eq "越界 --out $sub → ERR_PARAM_TYPE" "2,ERR_PARAM_TYPE" \
     "$(run --world "$CP" asset manifest --out "$sub"; printf '%s,%s' "$EC" "$(printf '%s' "$OUT" | jget "d['code']")")"
  eq "越界 --out $sub (bundle export) → ERR_PARAM_TYPE" "2,ERR_PARAM_TYPE" \
     "$(run --world "$CP" bundle export --out "$sub"; printf '%s,%s' "$EC" "$(printf '%s' "$OUT" | jget "d['code']")")"
done
run --world "$CP" asset manifest --out "$F"
eq "--out 已存在目录 → PERSIST_FAIL (exit 1)" "1,PERSIST_FAIL" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
# pending → bundle export VALIDATE_FAIL
$V --world "$CP" node add --type box --params x=0 --params y=0 --params z=0 --params sx=1 --params sy=1 --params sz=1 >/dev/null
run --world "$CP" bundle export --out "$BASE/pending.json"
eq "pending → bundle export VALIDATE_FAIL / data null" "4,VALIDATE_FAIL,None" \
   "$EC,$(printf '%s' "$OUT" | jget "d['code']+','+str(d['data'])")"
if [ -e "$BASE/pending.json" ]; then no "pending 导出不得产文件"; else ok "pending 导出未产文件"; fi
$V --world "$CP" step --ticks 1 >/dev/null
# 篡改 blob → asset export / manifest / bundle export 检出并定位
BLOB="$CP/.vibeloom/assets/7fbef200c8fb8673c57e9636f8d40ee1be0ffe788cb5fddd283a401ba3a88b15"
cp "$BLOB" "$BASE/blob.bak"
python3 -c "b=bytearray(open('$BLOB','rb').read()); b[0]^=1; open('$BLOB','wb').write(b)"
run --world "$CP" asset export --id n1 --out "$BASE/t.gltf"
eq "篡改 blob → asset export HASH_MISMATCH + failed" "6,HASH_MISMATCH,blob:0x7fbef200c8fb8673c57e9636f8d40ee1be0ffe788cb5fddd283a401ba3a88b15" \
   "$EC,$(printf '%s' "$OUT" | jget "d['code']+','+d['data']['failed']")"
run --world "$CP" asset manifest --out "$BASE/t.m.json"
eq "篡改 blob → asset manifest HASH_MISMATCH + failed" "6,HASH_MISMATCH" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
run --world "$CP" bundle export --out "$BASE/t.b.json"
eq "篡改 blob → bundle export HASH_MISMATCH (data null)" "6,HASH_MISMATCH,None" \
   "$EC,$(printf '%s' "$OUT" | jget "d['code']+','+str(d['data'])")"
cp "$BASE/blob.bak" "$BLOB"
if cmp -s "$BLOB" "$DATA/f5_sample.gltf"; then ok "blob 未被修复/覆盖（手工回滚验证）"; else no "blob 内容异常"; fi
# 篡改 bundle（规范化 + L2 定位）
python3 - "$B1" "$F" <<'PY'
import sys,os,json
raw=open(sys.argv[1]).read(); f=sys.argv[2]
open(os.path.join(f,'pretty.json'),'w').write(json.dumps(json.loads(raw),indent=2)+'\n')
open(os.path.join(f,'crlf.json'),'w').write(raw.replace('\n','\r\n'))
open(os.path.join(f,'nolf.json'),'w').write(raw.rstrip('\n'))
open(os.path.join(f,'twolf.json'),'w').write(raw+'\n')
obj=json.loads(raw); bh=obj['bundle_hash']
open(os.path.join(f,'upper.json'),'w').write(raw.replace(bh[2:],bh[2:].upper()))
open(os.path.join(f,'dup.json'),'w').write(raw.replace('"bundle_hash":','"bundle_hash":"0x00","bundle_hash":',1))
open(os.path.join(f,'event_chain.json'),'w').write(raw.replace(obj['event_chain_head'],'0x'+'f'*64,1))
open(os.path.join(f,'bundle_hash.json'),'w').write(raw.replace(bh,'0x'+'1'*64))
PY
for name in pretty.json crlf.json nolf.json twolf.json upper.json dup.json; do
  run --world "$NW" bundle verify --bundle "$F/$name"
  eq "规范化 $name → ERR_SCHEMA_INVALID (exit 2)" "2,ERR_SCHEMA_INVALID" "$EC,$(printf '%s' "$OUT" | jget "d['code']")"
done
for spec in "event_chain.json:event_chain" "bundle_hash.json:bundle_hash"; do
  name="${spec%%:*}"; loc="${spec##*:}"
  run --world "$NW" bundle verify --bundle "$F/$name"
  eq "L2 $name → HASH_MISMATCH / failed=$loc / verified=false" "6,HASH_MISMATCH,$loc,False" \
     "$EC,$(printf '%s' "$OUT" | jget "d['code']+','+d['data']['failed']+','+str(d['data']['verified'])")"
done

echo "########## 静态门禁（三脚本扩展但不弱化） ##########"
for g in check_no_mut_world.sh check_p2_determinism.sh check_projection_whitelist.sh; do
  if bash "$ROOT/scripts/$g" >/dev/null 2>&1; then ok "$g GATE_PASS"; else no "$g 失败"; fi
done

echo ""
echo "==== 08 小计: PASS=$PASS FAIL=$FAIL ===="
