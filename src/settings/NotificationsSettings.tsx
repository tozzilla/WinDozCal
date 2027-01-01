import { inputClass } from "@/components/ui/field";
import { errorText, useT } from "@/i18n";
import { cn } from "@/lib/utils";
import { useSettings, useUpdateSettings } from "@/providers/queries";
import { DEFAULT_REMINDERS } from "@/types";
import { FieldRow } from "./rows";

/** Sezione Notifications (PRD §34): promemoria predefinito dei nuovi eventi (ADR 027). */
export function NotificationsSettings() {
  const t = useT();
  const message = (err: unknown) => (err ? errorText(err) : t("settings.general.unknownError"));
  const { data: settings, isPending, error: loadError } = useSettings();
  const update = useUpdateSettings();

  if (isPending) return <p className="text-sm text-muted-foreground">{t("settings.general.loading")}</p>;
  if (!settings) return <p className="text-sm text-destructive">{t("settings.general.loadFailed", { error: message(loadError) })}</p>;

  return (
    <div className="max-w-2xl">
      <FieldRow label={t("settings.defaultReminder.label")} description={t("settings.defaultReminder.hint")}>
        <select
          aria-label={t("settings.defaultReminder.label")}
          className={cn(inputClass, "w-auto bg-card")}
          disabled={update.isPending}
          value={settings.default_reminder ?? ""}
          onChange={(e) => update.mutate({ ...settings, default_reminder: e.target.value === "" ? null : Number(e.target.value) })}
        >
          <option value="">{t("settings.defaultReminder.none")}</option>
          {DEFAULT_REMINDERS.map((n) => (
            <option key={n} value={n}>
              {t("settings.defaultReminder.before", { n })}
            </option>
          ))}
        </select>
      </FieldRow>
      {update.isError && (
        <p role="alert" className="mt-3 text-sm text-destructive">
          {t("settings.general.saveFailed", { error: message(update.error) })}
        </p>
      )}
    </div>
  );
}
