export function storedPageOrder(count: number) {
  return Array.from({ length: count }, (_, index) => index + 1);
}

export function hasPageMoves(order: readonly number[]) {
  return order.some((page, index) => page !== index + 1);
}

export function movePage(order: number[], page: number, destination: number) {
  const from = order.indexOf(page);
  const to = order.indexOf(destination);
  if (from < 0 || to < 0 || from === to) return order;
  const updated = [...order];
  updated.splice(from, 1);
  updated.splice(to, 0, page);
  return updated;
}
