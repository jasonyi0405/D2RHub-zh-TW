import type { ReactNode, SyntheticEvent } from "react";
import type { DndContextProps } from "@dnd-kit/core";
import { useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { uiCopy } from "../../../localization/locale";
import type { AccountMeta } from "../../../store/types";

/** Screen reader text; the drag library only ships English. */
export function accountSortAccessibility(accounts: AccountMeta[], language?: string | null): DndContextProps["accessibility"] {
  const name = (id: string | number) => accounts.find(account => account.id === id)?.display_name || String(id);
  const place = (id: string | number) => accounts.findIndex(account => account.id === id) + 1;
  return {
    screenReaderInstructions: { draggable: uiCopy("按空格拿起，用方向键移动，再按空格放下，按 Esc 取消。",
      "Press Space to pick up, move with the arrow keys, press Space again to drop, or Esc to cancel.", language) },
    announcements: {
      onDragStart: ({ active }) => uiCopy("已拿起 {name}", "Picked up {name}", language, { name: name(active.id) }),
      onDragOver: ({ active, over }) => over ? uiCopy("{name} 移到第 {place} 位", "{name} moved to position {place}", language,
        { name: name(active.id), place: place(over.id) }) : undefined,
      onDragEnd: ({ active }) => uiCopy("已放下 {name}", "Dropped {name}", language, { name: name(active.id) }),
      onDragCancel: ({ active }) => uiCopy("已取消移动 {name}", "Move of {name} cancelled", language, { name: name(active.id) }),
    },
  };
}

/**
 * A Settings account card. The select button covers the whole card, so unlike
 * the dashboard card it has to be able to start a drag; only the checkbox cannot.
 */
export function SortableAccountOption({ id, name, language, selected, disabled, children }: {
  id: string; name: string; language?: string | null; selected: boolean; disabled: boolean; children: ReactNode;
}) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({
    id, disabled, transition: { duration: 200, easing: "cubic-bezier(.2,.8,.2,1)" },
  });
  const hint = uiCopy("拖动可调整顺序", "Drag to reorder", language);
  const canStartDrag = ({ target, currentTarget }: SyntheticEvent<HTMLElement>) =>
    !disabled && target instanceof Element && currentTarget.contains(target) && !target.closest("label, input");
  return (
    <div
      ref={setNodeRef}
      {...attributes}
      role="group"
      tabIndex={disabled ? -1 : 0}
      aria-label={`${name} · ${hint}`}
      title={disabled ? undefined : hint}
      className="account-option w-full text-left"
      data-i18n-skip-attrs="title aria-label"
      data-selected={selected ? "true" : "false"}
      data-dragging={isDragging || undefined}
      data-sortable-disabled={disabled || undefined}
      onMouseDown={event => { if (canStartDrag(event)) listeners?.onMouseDown?.(event); }}
      onTouchStart={event => { if (canStartDrag(event)) listeners?.onTouchStart?.(event); }}
      onKeyDown={event => { if (!disabled && event.target === event.currentTarget) listeners?.onKeyDown?.(event); }}
      style={{ transform: CSS.Transform.toString(transform), transition }}
    >
      {children}
    </div>
  );
}
