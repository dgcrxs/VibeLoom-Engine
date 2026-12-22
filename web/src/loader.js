/**
 * P-01 场景描述加载器：本地文件选择 + 同源只读 URL GET（docs/64 §8.4 / docs/66 §5.1）。
 * 只读铁律：仅 fetch GET + credentials:'omit' + redirect:'error'；禁跨站/写请求/携带凭据；
 * 不读取本地 World 文件（world.bin / events.log）。
 */

import { CODES, GUARDS } from './scene/constants.js';

function fail(code, field) {
  return { ok: false, code, field: String(field || '') };
}

function checkBytes(text) {
  const bytes = new TextEncoder().encode(text).length;
  if (bytes > GUARDS.maxJsonBytes) return fail(CODES.BUDGET_EXCEEDED, 'json_bytes');
  return null;
}

/** 本地文件选择（File API，file:// 场景也可用，不发起 fetch） */
export async function loadFromFile(file) {
  if (!file) return fail(CODES.ERR_SCHEMA_INVALID, 'file');
  if (file.size > GUARDS.maxJsonBytes) return fail(CODES.BUDGET_EXCEEDED, 'json_bytes');
  try {
    const text = await file.text();
    const err = checkBytes(text);
    if (err) return err;
    return { ok: true, text, origin: 'file' };
  } catch (_) {
    return fail(CODES.ERR_SCHEMA_INVALID, 'file.read');
  }
}

/** 同源只读 GET 是否可用（纯 file:// 部署时禁用 URL 输入） */
export function isSameOriginHttpAvailable() {
  return location.protocol === 'http:' || location.protocol === 'https:';
}

/**
 * 同源只读 URL GET（仅 GET，credentials:'omit'，redirect:'error'）。
 * 拒绝跨 origin、非 http(s) 协议、data:/blob:/javascript:、超大响应。
 */
export async function loadFromSameOriginUrl(rawInput) {
  if (!isSameOriginHttpAvailable()) {
    return fail(CODES.ERR_PARAM_TYPE, 'url.protocol');
  }
  let url;
  try {
    url = new URL(String(rawInput || '').trim(), location.href);
  } catch (_) {
    return fail(CODES.ERR_PARAM_TYPE, 'url');
  }
  if (url.origin !== location.origin) {
    return fail(CODES.ERR_PARAM_TYPE, 'url.origin');
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') {
    return fail(CODES.ERR_PARAM_TYPE, 'url.protocol');
  }
  if (url.username || url.password) {
    return fail(CODES.ERR_PARAM_TYPE, 'url.credentials');
  }

  let resp;
  try {
    resp = await fetch(url.href, {
      method: 'GET',
      credentials: 'omit',
      redirect: 'error',
      cache: 'no-store',
    });
  } catch (_) {
    return fail(CODES.ERR_PARAM_TYPE, 'url.fetch');
  }
  if (!resp.ok) return fail(CODES.ERR_PARAM_TYPE, `url.status:${resp.status}`);

  const ct = (resp.headers.get('content-type') || '').split(';')[0].trim().toLowerCase();
  if (ct && ct !== 'application/json' && ct !== 'text/plain' && ct !== 'application/octet-stream') {
    return fail(CODES.ERR_SCHEMA_INVALID, 'url.content-type');
  }

  // 响应体字节上限（≤ 1 MiB），超限即中止读取，不 OOM
  const lenHeader = resp.headers.get('content-length');
  if (lenHeader !== null && Number(lenHeader) > GUARDS.maxJsonBytes) {
    return fail(CODES.BUDGET_EXCEEDED, 'json_bytes');
  }
  const text = await resp.text();
  const err = checkBytes(text);
  if (err) return err;
  return { ok: true, text, origin: 'same-origin', url: url.href };
}
