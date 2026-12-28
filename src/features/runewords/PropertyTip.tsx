import { useLayoutEffect, useRef, useState } from "react";
import { Dices } from "lucide-react";
import type { UiLanguage } from "../../localization/locale";
import { itemName, typeLabel, type RunewordCopy } from "./copy";
import type { Runeword } from "./model";
import { magicProperties } from "./magicProperties";

export const PROPERTY_TIP_ID = "runeword-properties";
const GAP = 8;

/** Sits beside the card so the pointer can keep moving down a column; below or above it when there is no room. */
function place(card: DOMRect, width: number, height: number) {
  const clamp = (value: number, limit: number) => Math.max(GAP, Math.min(value, limit - GAP));
  const top = clamp(card.top, window.innerHeight - height);
  if (card.right + GAP + width + GAP <= window.innerWidth) return { left: card.right + GAP, top };
  if (card.left - GAP - width >= GAP) return { left: card.left - GAP - width, top };
  // Without room on either side, overlap the card as little as possible.
  const roomBelow = window.innerHeight - card.bottom >= height + 2 * GAP
    || (card.top < height + 2 * GAP && window.innerHeight - card.bottom >= card.top);
  return {
    left: clamp(card.left, window.innerWidth - width),
    top: roomBelow ? clamp(card.bottom + GAP, window.innerHeight - height) : Math.max(GAP, card.top - GAP - height),
  };
}

export function PropertyTip({ word, card, copy, language }: {
  word: Runeword;
  card: HTMLElement;
  copy: RunewordCopy;
  language: UiLanguage;
}) {
  const tip = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: 0, top: 0 });
  useLayoutEffect(() => {
    const { offsetWidth, offsetHeight } = tip.current!;
    setPosition(place(card.getBoundingClientRect(), offsetWidth, offsetHeight));
  }, [word, card, language]);
  return (
    <div ref={tip} id={PROPERTY_TIP_ID} role="tooltip" className="runeword-tip" style={position}>
      <strong>{itemName(word, language)}</strong> <span>{typeLabel(word, copy)}</span>
      <ul>
        {magicProperties(word.id, language).map(([before, roll, after]) => (
          <li key={`${before}${roll}${after}`}>{before}{roll && <b>{roll}</b>}{after}{roll && <Dices size={13} aria-hidden="true" />}</li>
        ))}
      </ul>
    </div>
  );
}
