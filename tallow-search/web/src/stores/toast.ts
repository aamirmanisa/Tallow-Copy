import { writable, get } from 'svelte/store';

export type ToastType = 'success' | 'error' | 'info' | 'warning';

export interface ToastItem {
  id: number;
  type: ToastType;
  message: string;
}

let nextId = 0;

function createToastStore() {
  const { subscribe, update } = writable<ToastItem[]>([]);

  function add(type: ToastType, message: string) {
    const id = nextId++;
    update(items => {
      const next = [...items, { id, type, message }];
      // max 3 visible
      return next.length > 3 ? next.slice(-3) : next;
    });
    setTimeout(() => remove(id), 5000);
  }

  function remove(id: number) {
    update(items => items.filter(t => t.id !== id));
  }

  return {
    subscribe,
    success: (message: string) => add('success', message),
    error: (message: string) => add('error', message),
    info: (message: string) => add('info', message),
    warning: (message: string) => add('warning', message),
    remove,
  };
}

export const toast = createToastStore();
