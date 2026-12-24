// Small helpers every screen part uses
export const $ = id => document.getElementById(id);
export const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
export const fmt = s => Math.floor(s / 60) + ':' + String(Math.floor(s % 60)).padStart(2, '0');

let sayT;
export function say(text, keep) {
  $('msg').textContent = text || '';
  $('msg').title = text || '';
  clearTimeout(sayT);
  if (text && !keep) sayT = setTimeout(() => ($('msg').textContent = ''), 6000);
}
// Window preferences; a browser that forbids storage just forgets them
export const store = {
  get: k => {
    try {
      return localStorage[k];
    } catch {
      return undefined;
    }
  },
  set: (k, v) => {
    try {
      localStorage[k] = v;
    } catch {
      /* private mode */
    }
  },
};
