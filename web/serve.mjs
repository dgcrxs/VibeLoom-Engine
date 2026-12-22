/**
 * Node 原生静态文件服务（零外部依赖，仅本地/CI，docs/64 §5.3 / §8.3）。
 * 用法：node web/serve.mjs [--port 4173] [--host 127.0.0.1]
 * 响应头带 CSP（与 index.html <meta> 双保险）；严格路径守卫，禁止越出 web/ 根目录。
 */

import http from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const WEB_ROOT = path.dirname(fileURLToPath(import.meta.url));
const MIME = Object.freeze({
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml; charset=utf-8',
  '.md': 'text/plain; charset=utf-8',
});

const CSP = [
  "default-src 'none'",
  "script-src 'self'",
  "style-src 'self'",
  "img-src 'self' data:",
  "connect-src 'self'",
  "font-src 'self'",
  "object-src 'none'",
  "base-uri 'none'",
  "form-action 'none'",
].join('; ');

function parseArgs(argv) {
  let port = 4173;
  let host = '127.0.0.1';
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--port' && argv[i + 1]) port = Number(argv[++i]);
    else if (argv[i] === '--host' && argv[i + 1]) host = argv[++i];
  }
  return { port, host };
}

const { port, host } = parseArgs(process.argv.slice(2));

const server = http.createServer(async (req, res) => {
  // 只读静态服务：仅 GET/HEAD；任何写方法一律拒绝（同源只读契约）
  if (req.method !== 'GET' && req.method !== 'HEAD') {
    res.writeHead(405, { 'Content-Security-Policy': CSP, 'Allow': 'GET, HEAD' });
    res.end('Method Not Allowed');
    return;
  }
  try {
    const url = new URL(req.url, `http://${host}:${port}`);
    let rel = decodeURIComponent(url.pathname);
    if (rel === '/' || rel === '') rel = '/index.html';
    const full = path.resolve(WEB_ROOT, '.' + rel);
    // 路径守卫：解析后必须在 WEB_ROOT 内
    if (full !== WEB_ROOT && !full.startsWith(WEB_ROOT + path.sep)) {
      res.writeHead(403, { 'Content-Security-Policy': CSP });
      res.end('Forbidden');
      return;
    }
    const info = await stat(full);
    if (!info.isFile()) {
      res.writeHead(404, { 'Content-Security-Policy': CSP });
      res.end('Not Found');
      return;
    }
    const ext = path.extname(full).toLowerCase();
    const body = await readFile(full);
    res.writeHead(200, {
      'Content-Security-Policy': CSP,
      'Content-Type': MIME[ext] || 'application/octet-stream',
      'Content-Length': body.length,
      'Cache-Control': 'no-store',
      'X-Content-Type-Options': 'nosniff',
    });
    res.end(req.method === 'HEAD' ? undefined : body);
  } catch (_) {
    res.writeHead(404, { 'Content-Security-Policy': CSP });
    res.end('Not Found');
  }
});

server.listen(port, host, () => {
  process.stdout.write(`VibeLoom F4 readonly preview server: http://${host}:${port}/\n`);
});
