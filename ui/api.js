// In the app the backend answers on mp://; the QA server answers the same paths under /api
const BASE = location.protocol.startsWith('http') && location.port ? '/api' : 'mp://localhost';
export const url = (path, q = {}) =>
  BASE +
  path +
  '?' +
  Object.entries(q)
    .map(([k, v]) => k + '=' + encodeURIComponent(v).replace(/'/g, '%27'))
    .join('&');
async function call(path, q, body) {
  const r = await fetch(url(path, q), body === undefined ? {} : { method: 'POST', body: JSON.stringify(body) });
  if (!r.ok) throw new Error((await r.text()) || 'Error ' + r.status);
  return r;
}
export const get = (path, q) => call(path, q).then(r => r.json());
export const post = (path, body, q) => call(path, q, body ?? null).then(r => r.json());
export const bytes = (path, q) => call(path, q).then(r => r.arrayBuffer());
export const coverUrl = t => url('/cover', { f: t.file });
