// Keeps a popup menu inside the window: anchored to a button for the
// desktop toolbar, it would run off the edge where the toolbar wraps (on a
// phone, the buttons sit at the left).
export function onScreen(node: HTMLElement) {
  const MARGIN = 8;
  const place = () => {
    node.style.translate = "";
    node.style.maxWidth = `calc(100vw - ${2 * MARGIN}px)`;
    const rect = node.getBoundingClientRect();
    let shift = 0;
    if (rect.left < MARGIN) shift = MARGIN - rect.left;
    else if (rect.right > innerWidth - MARGIN) shift = innerWidth - MARGIN - rect.right;
    if (shift) node.style.translate = `${Math.round(shift)}px 0`;
  };
  place();
  addEventListener("resize", place);
  return {
    destroy() {
      removeEventListener("resize", place);
    },
  };
}
