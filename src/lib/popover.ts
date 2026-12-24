export interface PopoverSize {
  width: number;
  height: number;
}

export interface ViewportSize {
  width: number;
  height: number;
}

export interface PopoverPositionOptions {
  gap?: number;
  margin?: number;
  matchWidth?: boolean;
}

export interface PopoverPosition {
  top: number;
  left: number;
  width: number;
}

export interface AnchoredPopoverParams {
  anchor: HTMLElement | null;
  matchWidth?: boolean;
  gap?: number;
  margin?: number;
}

export function computePopoverPosition(
  anchor: DOMRect,
  popover: PopoverSize,
  viewport: ViewportSize,
  options: PopoverPositionOptions = {},
): PopoverPosition {
  const gap = options.gap ?? 4;
  const margin = options.margin ?? 8;
  const width = options.matchWidth ? anchor.width : popover.width;
  const maxLeft = Math.max(margin, viewport.width - width - margin);
  const left = Math.min(Math.max(anchor.left, margin), maxLeft);

  let top = anchor.bottom + gap;
  if (top + popover.height > viewport.height - margin) {
    const above = anchor.top - gap - popover.height;
    top = above >= margin ? above : Math.max(margin, viewport.height - popover.height - margin);
  }
  return { top: Math.round(top), left: Math.round(left), width: Math.round(width) };
}

export function containingBlockOffset(node: HTMLElement): { top: number; left: number } {
  let ancestor = node.parentElement;
  while (ancestor && ancestor !== document.body && ancestor !== document.documentElement) {
    const style = window.getComputedStyle(ancestor);
    const contained =
      (style.transform && style.transform !== "none") ||
      (style.filter && style.filter !== "none") ||
      (style.backdropFilter && style.backdropFilter !== "none") ||
      (style.perspective && style.perspective !== "none");
    if (contained) {
      const rect = ancestor.getBoundingClientRect();
      return { top: rect.top, left: rect.left };
    }
    ancestor = ancestor.parentElement;
  }
  return { top: 0, left: 0 };
}

export function anchoredPopover(
  node: HTMLElement,
  params: AnchoredPopoverParams,
) {
  let current = params;
  let frame = 0;

  function position() {
    if (!current.anchor) {
      return;
    }
    const rect = current.anchor.getBoundingClientRect();
    const bounding = node.getBoundingClientRect();
    const popoverWidth = current.matchWidth ? rect.width : node.offsetWidth || bounding.width;
    const popoverHeight = node.offsetHeight || bounding.height;
    const result = computePopoverPosition(
      rect,
      { width: popoverWidth, height: popoverHeight },
      { width: window.innerWidth, height: window.innerHeight },
      { gap: current.gap, margin: current.margin, matchWidth: current.matchWidth },
    );
    const offset = containingBlockOffset(node);
    node.style.position = "fixed";
    node.style.top = `${result.top - offset.top}px`;
    node.style.left = `${result.left - offset.left}px`;
    node.style.right = "auto";
    node.style.bottom = "auto";
    node.style.zIndex = "300";
    if (current.matchWidth) {
      node.style.width = `${result.width}px`;
    }
  }

  function schedule() {
    if (frame) {
      cancelAnimationFrame(frame);
    }
    frame = requestAnimationFrame(() => {
      frame = 0;
      position();
    });
  }

  position();
  schedule();
  window.addEventListener("resize", schedule);
  window.addEventListener("scroll", schedule, true);
  document.addEventListener("animationend", schedule, true);
  document.addEventListener("transitionend", schedule, true);
  const resizeObserver =
    typeof ResizeObserver !== "undefined" ? new ResizeObserver(schedule) : null;
  resizeObserver?.observe(node);

  return {
    update(next: AnchoredPopoverParams) {
      current = next;
      schedule();
    },
    destroy() {
      if (frame) {
        cancelAnimationFrame(frame);
      }
      window.removeEventListener("resize", schedule);
      window.removeEventListener("scroll", schedule, true);
      document.removeEventListener("animationend", schedule, true);
      document.removeEventListener("transitionend", schedule, true);
      resizeObserver?.disconnect();
    },
  };
}
