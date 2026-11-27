import { tick } from 'svelte';

let nextId = 0;
let closeActive: (() => void) | undefined;

/** Custom presentation with the original select retained for Svelte bindings and forms. */
export function customSelect(select: HTMLSelectElement, _value?: unknown) {
  const button = document.createElement('button');
  const menu = document.createElement('div');
  const id = `luma-options-${++nextId}`;
  button.type = 'button';
  button.className = `${select.className} custom-select-trigger`;
  button.setAttribute('role', 'combobox');
  button.setAttribute('aria-haspopup', 'listbox');
  button.setAttribute('aria-controls', id);
  button.setAttribute('aria-expanded', 'false');
  menu.id = id;
  menu.className = 'custom-select-menu';
  menu.setAttribute('role', 'listbox');
  menu.setAttribute('popover', 'manual');
  select.before(button);
  select.after(menu);
  select.classList.add('custom-select-native');
  select.setAttribute('aria-hidden', 'true');
  select.tabIndex = -1;
  let opened = false;
  let active = -1;
  let destroyed = false;
  let search = '';
  let searchTime = 0;
  const options = () => Array.from(select.options);
  const enabled = (option: HTMLOptionElement) =>
    !option.disabled &&
    !(option.parentElement instanceof HTMLOptGroupElement && option.parentElement.disabled);

  function label() {
    if (select.getAttribute('aria-label')) return select.getAttribute('aria-label')!;
    // Inserting the button makes it the implicit label's first control, so
    // select.labels can become empty. Keep using the surrounding label.
    const parent = (select.closest('label') || select.labels?.[0])?.cloneNode(true) as
      HTMLElement | undefined;
    parent
      ?.querySelectorAll('select,button,input,textarea,[role="listbox"]')
      .forEach((el) => el.remove());
    return parent?.textContent?.trim() || 'Choose an option';
  }
  function sync() {
    if (destroyed) return;
    button.textContent = select.selectedOptions[0]?.textContent?.trim() || 'Choose an option';
    button.disabled = select.disabled;
    button.setAttribute('aria-label', label());
    menu.setAttribute('aria-label', label());
    for (const name of ['aria-describedby', 'aria-labelledby', 'aria-invalid', 'title']) {
      const value = select.getAttribute(name);
      if (value) button.setAttribute(name, value);
      else button.removeAttribute(name);
    }
    if (select.required) button.setAttribute('aria-required', 'true');
    else button.removeAttribute('aria-required');
    if (select.disabled) close();
    if (opened) render();
  }
  function position() {
    if (!opened) return;
    const rect = button.getBoundingClientRect();
    const viewport = window.visualViewport;
    const left = viewport?.offsetLeft || 0,
      top = viewport?.offsetTop || 0;
    const width = viewport?.width || innerWidth,
      height = viewport?.height || innerHeight;
    const below = top + height - rect.bottom - 12;
    const above = rect.top - top - 12;
    const upwards = below < Math.min(240, menu.scrollHeight) && above > below;
    menu.style.width = `${Math.min(rect.width, width - 16)}px`;
    menu.style.maxHeight = `${Math.max(44, Math.min(320, upwards ? above : below))}px`;
    menu.style.left = `${Math.max(left + 8, Math.min(rect.left, left + width - menu.offsetWidth - 8))}px`;
    menu.style.top = `${upwards ? rect.top - menu.offsetHeight - 6 : rect.bottom + 6}px`;
  }
  function highlight() {
    for (const [index, child] of Array.from(menu.children).entries()) {
      child.classList.toggle('active', index === active);
    }
    if (active >= 0) {
      button.setAttribute('aria-activedescendant', `${id}-${active}`);
      menu.children[active]?.scrollIntoView({ block: 'nearest' });
    }
  }
  function render() {
    menu.replaceChildren(
      ...options().map((option, index) => {
        const item = document.createElement('div');
        item.id = `${id}-${index}`;
        item.className = 'custom-select-option';
        item.setAttribute('role', 'option');
        item.setAttribute('aria-selected', String(option.selected));
        item.setAttribute('aria-disabled', String(!enabled(option)));
        item.textContent = option.textContent?.trim() || '';
        item.addEventListener('pointerdown', (event) => event.preventDefault());
        item.addEventListener('click', (event) => {
          event.preventDefault();
          event.stopPropagation();
          if (enabled(option)) choose(index);
        });
        return item;
      })
    );
    position();
    highlight();
  }
  function open() {
    if (select.disabled || opened) return;
    closeActive?.();
    closeActive = close;
    opened = true;
    active = select.selectedIndex;
    button.setAttribute('aria-expanded', 'true');
    menu.showPopover();
    render();
  }
  function close() {
    if (!opened) return;
    opened = false;
    menu.hidePopover();
    button.setAttribute('aria-expanded', 'false');
    button.removeAttribute('aria-activedescendant');
    if (closeActive === close) closeActive = undefined;
  }
  function choose(index: number) {
    select.selectedIndex = index;
    select.dispatchEvent(new Event('input', { bubbles: true }));
    select.dispatchEvent(new Event('change', { bubbles: true }));
    close();
    sync();
    void tick().then(sync);
    button.focus();
  }
  function keys(event: KeyboardEvent) {
    if (event.key === 'Tab') {
      close();
      return;
    }
    if (event.key === 'Escape') {
      if (opened) {
        event.preventDefault();
        event.stopPropagation();
        close();
      }
      return;
    }
    if (['Enter', ' '].includes(event.key)) {
      event.preventDefault();
      event.stopPropagation();
      if (opened && active >= 0 && enabled(options()[active])) choose(active);
      else open();
      return;
    }
    if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
      event.preventDefault();
      event.stopPropagation();
      open();
      const indices = options().flatMap((option, index) => (enabled(option) ? [index] : []));
      const current = indices.indexOf(active);
      active =
        event.key === 'Home'
          ? indices[0]
          : event.key === 'End'
            ? indices.at(-1)!
            : indices[
                Math.max(
                  0,
                  Math.min(indices.length - 1, current + (event.key === 'ArrowDown' ? 1 : -1))
                )
              ];
      highlight();
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      event.stopPropagation();
      open();
      search = Date.now() - searchTime > 700 ? event.key : search + event.key;
      searchTime = Date.now();
      const index = options().findIndex(
        (option) =>
          enabled(option) &&
          option.textContent?.trim().toLowerCase().startsWith(search.toLowerCase())
      );
      if (index >= 0) {
        active = index;
        highlight();
      }
    }
  }
  function outside(event: PointerEvent) {
    if (!button.contains(event.target as Node) && !menu.contains(event.target as Node)) close();
  }
  function scroll(event: Event) {
    if (!menu.contains(event.target as Node)) position();
  }
  function reset() {
    void tick().then(sync);
  }
  function invalid(event: Event) {
    event.preventDefault();
    button.focus();
    open();
  }
  button.addEventListener('click', () => (opened ? close() : open()));
  button.addEventListener('keydown', keys);
  button.addEventListener('blur', close);
  select.addEventListener('change', reset);
  select.addEventListener('invalid', invalid);
  select.form?.addEventListener('reset', reset);
  document.addEventListener('pointerdown', outside);
  window.addEventListener('scroll', scroll, true);
  window.addEventListener('resize', position);
  window.visualViewport?.addEventListener('resize', position);
  const observer = new MutationObserver(sync);
  observer.observe(select, {
    attributes: true,
    childList: true,
    subtree: true,
    characterData: true
  });
  void tick().then(sync);
  return {
    update(_value?: unknown) {
      void tick().then(sync);
    },
    destroy() {
      destroyed = true;
      close();
      observer.disconnect();
      button.remove();
      menu.remove();
      document.removeEventListener('pointerdown', outside);
      window.removeEventListener('scroll', scroll, true);
      window.removeEventListener('resize', position);
      window.visualViewport?.removeEventListener('resize', position);
      select.removeEventListener('change', reset);
      select.removeEventListener('invalid', invalid);
      select.form?.removeEventListener('reset', reset);
    }
  };
}
