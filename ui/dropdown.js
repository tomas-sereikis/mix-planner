// The filter lists: a hidden <select> keeps the value, the button and menu match the rest of the app
import { esc } from './dom.js';

let menu = null;
export function closeDropdown() {
  menu?.remove();
  menu = null;
}
addEventListener('mousedown', e => menu && !e.target.closest('.pop,.dd') && closeDropdown(), true);
addEventListener('resize', closeDropdown);

export function dropdown(select) {
  const button = document.createElement('button');
  button.className = 'dd';
  button.dataset.for = select.id;
  select.after(button);
  const show = () => {
    button.textContent = select.selectedOptions[0]?.textContent ?? '';
    button.classList.toggle('set', select.selectedIndex > 0);
  };
  button.onclick = () => {
    const mine = menu?.dataset.for === select.id;
    closeDropdown();
    if (mine) return;
    menu = document.createElement('div');
    menu.className = 'pop';
    menu.dataset.for = select.id;
    menu.innerHTML = [...select.options]
      .map((o, i) => `<div class="it ${o.selected ? 'on' : ''}" data-i="${i}">${esc(o.textContent)}</div>`)
      .join('');
    document.body.append(menu);
    const r = button.getBoundingClientRect();
    menu.style.minWidth = r.width + 'px';
    menu.style.left = r.left + 'px';
    // Opens upwards when there is no room below
    const h = menu.offsetHeight;
    menu.style.top = (r.bottom + 3 + h < innerHeight ? r.bottom + 3 : Math.max(8, r.top - 3 - h)) + 'px';
    menu.onclick = e => {
      const it = e.target.closest('.it');
      if (!it) return;
      select.selectedIndex = +it.dataset.i;
      closeDropdown();
      show();
      select.dispatchEvent(new Event('change'));
    };
  };
  show();
  return show;
}
