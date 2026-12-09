import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, type McpAccess } from "../../../api";
import { t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { Segmented } from "../../../ui/controls";
import { ConfirmDialog } from "../../../ui/Dialog";
import { copyText } from "../../../ui/Toast";
import { useRow } from "../kit/rowError";
import { SettingRow } from "../kit/SettingRow";

const LEVELS: readonly McpAccess[] = ["off", "read", "manage", "play"];

function AccessControl() {
  const row = useRow();
  const [asking, setAsking] = useState(false);
  const set = (mcpAccess: McpAccess) => {
    row.setResult(null);
    row.write({ mcpAccess }).catch(row.fail);
  };
  return (
    <>
      <Segmented
        label={t("settings.mcp")}
        value={row.ctx.s.mcpAccess}
        options={LEVELS.map((value) => ({ value, label: t(`settings.mcpLevel.${value}`) }))}
        onChange={(v) => (v === "play" ? setAsking(true) : set(v))}
      />
      <ConfirmDialog
        open={asking}
        onClose={() => setAsking(false)}
        onConfirm={() => {
          setAsking(false);
          set("play");
        }}
        title={t("settings.mcpPlayTitle")}
        text={t("settings.mcpPlayText")}
        confirmLabel={t("settings.mcpPlayConfirm")}
      />
    </>
  );
}

function Setup() {
  const exe = useQuery({ queryKey: ["mcpExe"], queryFn: api.mcpExe, staleTime: Infinity });
  if (!exe.data) return null;
  const json = JSON.stringify({ mcpServers: { roalt: { command: exe.data, args: ["--mcp"] } } }, null, 2);
  const cli = `claude mcp add roalt -- "${exe.data}" --mcp`;
  return (
    <div className="mt-3 flex flex-wrap gap-2">
      <Button size="sm" icon="copy" onClick={() => void copyText(json, t("settings.mcpCopied"))}>{t("settings.mcpCopyJson")}</Button>
      <Button size="sm" icon="copy" onClick={() => void copyText(cli, t("settings.mcpCopied"))}>{t("settings.mcpCopyCli")}</Button>
    </div>
  );
}

function SetupWhenOn() {
  const row = useRow();
  return row.ctx.s.mcpAccess === "off" ? null : <Setup />;
}

export function McpRow() {
  return (
    <SettingRow id="mcp" below={<SetupWhenOn />}>
      <AccessControl />
    </SettingRow>
  );
}
