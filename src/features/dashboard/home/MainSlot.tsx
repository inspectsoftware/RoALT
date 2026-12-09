import type { AccountSummary, Instance } from "../../../api";
import { t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { accountName, Avatar } from "../../accounts/shared";
import { launchOne, useLaunchStep } from "../../launch/launchQueue";

export function MainSlot({ account, alts }: { account: AccountSummary; alts: Instance[] }) {
  const step = useLaunchStep();
  const where = (alts.find((i) => i.state === "inGame") ?? alts[0])?.target;
  const name = accountName(account);
  return (
    <section className="notice" aria-label={t("accounts.detail.main")}>
      <Avatar account={account} size={32} />
      <span className="flex-1 min-w-0 flex flex-col">
        <span className="stage-name">
          <span className="font-medium truncate">{name}</span>
          <span className="tag">{t("home.main")}</span>
        </span>
        <span className="text-fg-2 text-[13px]">{t("tuner.phase.mainNotRunning")}</span>
      </span>
      {where && (
        <Button size="md" variant="primary" icon="play" disabled={step !== null} aria-description={t("home.playAsHint")} onClick={() => void launchOne(account, where)}>
          {step ?? t("home.playAs", { name })}
        </Button>
      )}
    </section>
  );
}
