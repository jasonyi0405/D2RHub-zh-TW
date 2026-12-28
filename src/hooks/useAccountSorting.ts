import { useRef, useState } from "react";
import {
  closestCenter,
  type DragEndEvent,
  KeyboardSensor,
  MouseSensor,
  TouchSensor,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import { arrayMove, sortableKeyboardCoordinates } from "@dnd-kit/sortable";
import type { AccountMeta } from "../store/types";

type Reorder = (accountIds: string[]) => void | Promise<void>;

/** One account order, dragged from the dashboard or from Settings. */
export function useAccountSorting(accounts: AccountMeta[], onReorder: Reorder) {
  const [sorting, setSorting] = useState(false);
  const [pendingOrder, setPendingOrder] = useState<string[]>();
  const reorderQueue = useRef(Promise.resolve());
  const orderRanks = new Map(pendingOrder?.map((id, index) => [id, index]));
  const orderedAccounts = pendingOrder ? [...accounts].sort((a, b) =>
    (orderRanks.get(a.id) ?? orderRanks.size) - (orderRanks.get(b.id) ?? orderRanks.size)) : accounts;
  const sensors = useSensors(
    useSensor(MouseSensor, { activationConstraint: { distance: 6 } }),
    useSensor(TouchSensor, { activationConstraint: { delay: 180, tolerance: 8 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );

  /** `visible` is the filtered part of the list; hidden accounts keep their places. */
  const dragContext = (visible: AccountMeta[], disabled = false) => ({
    sensors,
    collisionDetection: closestCenter,
    onDragStart: () => setSorting(true),
    onDragCancel: () => setSorting(false),
    onDragEnd: ({ active, over }: DragEndEvent) => {
      setSorting(false);
      if (disabled || !over || active.id === over.id) return;
      const oldIndex = visible.findIndex(account => account.id === active.id);
      const newIndex = visible.findIndex(account => account.id === over.id);
      if (oldIndex < 0 || newIndex < 0) return;
      const reordered = arrayMove(visible, oldIndex, newIndex);
      const visibleIds = new Set(visible.map(account => account.id));
      let next = 0;
      const nextOrder = orderedAccounts.map(account => visibleIds.has(account.id) ? reordered[next++].id : account.id);
      setPendingOrder(nextOrder);
      const settle = () => setPendingOrder(current => current === nextOrder ? undefined : current);
      reorderQueue.current = reorderQueue.current.then(() => onReorder(nextOrder)).then(settle, settle);
    },
  });

  return { orderedAccounts, sorting, dragContext };
}
