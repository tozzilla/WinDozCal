import { cn } from "@/lib/utils";

/** Riga delle impostazioni: etichetta e descrizione a sinistra, controllo centrato a destra. */
export function FieldRow({ label, description, disabled, children }: { label: string; description?: string; disabled?: boolean; children: React.ReactNode }) {
  return (
    <div className={cn("flex items-center justify-between gap-6 py-3.5", disabled && "opacity-50")}>
      <div>
        <div className="text-[14px] font-semibold">{label}</div>
        {description && <p className="mt-0.5 max-w-[62ch] text-xs text-pretty text-muted-foreground">{description}</p>}
      </div>
      <div className="flex shrink-0 items-center gap-2 text-sm">{children}</div>
    </div>
  );
}

interface SwitchRowProps {
  label: string;
  description?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

export function SwitchRow({ label, description, checked, disabled, onChange }: SwitchRowProps) {
  return (
    <FieldRow label={label} description={description} disabled={disabled}>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          "relative h-5 w-9 shrink-0 rounded-full transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background",
          checked ? "bg-primary" : "bg-muted-foreground/70",
        )}
      >
        <span className={cn("absolute top-[3px] left-[3px] size-3.5 rounded-full bg-(--knob) shadow-sm transition-transform", checked && "translate-x-4")} />
      </button>
    </FieldRow>
  );
}
