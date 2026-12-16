const stack: string[] = [];

export function pushModal(id: string): void {
  stack.push(id);
}

export function popModal(id: string): void {
  const index = stack.lastIndexOf(id);
  if (index >= 0) {
    stack.splice(index, 1);
  }
}

export function isTopModal(id: string): boolean {
  return stack.length === 0 || stack[stack.length - 1] === id;
}
