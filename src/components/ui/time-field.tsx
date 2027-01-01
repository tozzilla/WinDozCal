import { useLayoutEffect, useRef, useState } from "react";
import { formatMinutes } from "@/utils/date";
import { parseTimeText, useTimeFormat } from "@/utils/timeFormat";
import { inputClass } from "./field";

const STEP = 15;
const LAST_MINUTE = 24 * 60 - 1;

const toMinutes = (value: string) => {
  const [h, m] = value.split(":").map(Number);
  return h * 60 + m;
};
const toValue = (minutes: number) => `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;

interface TimeFieldProps {
  /** `HH:MM`, qualunque sia il formato mostrato. */
  value: string;
  onChange: (value: string) => void;
  /** Messaggio del browser quando il testo non è un'ora: finché resta, il modulo non si invia. */
  invalidMessage: string;
  disabled?: boolean;
}

/**
 * Campo orario nel formato scelto (ADR 026). Il valore arriva al chiamante a ogni tasto, non all'uscita: in ogni
 * momento è quello che il testo varrebbe se confermato, quindi un salvataggio subito dopo aver scritto non perde nulla.
 * Uscita e Invio riscrivono solo il testo. Un testo non valido resta scritto all'uscita e blocca l'invio del modulo,
 * altrimenti un clic su Salva terrebbe l'ora vecchia in silenzio; con Invio torna all'ultimo valore valido.
 */
export function TimeField({ value, onChange, invalidMessage, disabled }: TimeFieldProps) {
  useTimeFormat();
  /** Testo in corso di scrittura e valore da cui si è partiti; `null` = si mostra il valore. */
  const [editing, setEditing] = useState<{ text: string; from: string } | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const invalid = editing !== null && !parseTimeText(editing.text);

  useLayoutEffect(() => {
    input.current?.setCustomValidity(invalid ? invalidMessage : "");
  }, [invalid, invalidMessage]);

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") {
      // Un testo non valido non invia il modulo: prima si vede l'ora che verrebbe salvata.
      if (invalid) e.preventDefault();
      setEditing(null);
    } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      const next = toMinutes(value) + (e.key === "ArrowUp" ? STEP : -STEP);
      setEditing(null);
      onChange(toValue(Math.min(Math.max(next, 0), LAST_MINUTE)));
    }
  };

  return (
    <input
      ref={input}
      type="text"
      autoComplete="off"
      spellCheck={false}
      disabled={disabled}
      aria-invalid={invalid}
      value={editing?.text ?? formatMinutes(toMinutes(value))}
      onChange={(e) => {
        const text = e.target.value;
        const from = editing?.from ?? value;
        setEditing({ text, from });
        onChange(parseTimeText(text) ?? from);
      }}
      onBlur={() => !invalid && setEditing(null)}
      onKeyDown={onKeyDown}
      className={inputClass}
    />
  );
}
