import { memo, type CSSProperties } from "react";
import type { AccountSummary } from "../../../api";
import { t } from "../../../i18n";
import { Icon } from "../../../ui/Icon";
import type { MenuAt } from "../../accounts/AccountMenu";
import { openAccountMenu } from "../usePlayAccountMenu";
import { accountName, Avatar, MainBadge, Status } from "../../accounts/shared";

export const Tile = memo(function Tile({
  account: a,
  on,
  can,
  live,
  focusable,
  presence,
  i,
  onMenu,
  onToggle,
  onFocusId,
}: {
  account: AccountSummary;
  on: boolean;
  can: boolean;
  live: boolean;
  focusable: boolean;
  presence: Parameters<typeof Status>[0]["presence"];
  i: number;
  onMenu: (at: MenuAt) => void;
  onToggle: (id: number, range: boolean) => void;
  onFocusId: (id: number) => void;
}) {
  return (
    <button
      type="button"
      data-tile
      data-id={a.id}
      className="btn pick launch-tile"
      aria-pressed={on}
      aria-disabled={!can || undefined}
      tabIndex={focusable ? 0 : -1}
      style={{ "--i": Math.min(i, 12) } as CSSProperties}
      onFocus={() => onFocusId(a.id)}
      aria-haspopup="menu"
      onContextMenu={(e) => openAccountMenu(e, a.id, onMenu)}
      onClick={(e) => e.detail < 2 && onToggle(a.id, e.shiftKey)}
    >
      <span aria-hidden="true" className="tick">
        <Icon name="check" size={14} />
      </span>
      <Avatar account={a} size={36} />
      <span className="flex-1 min-w-0 flex flex-col">
        <span className="flex items-center gap-1.5 min-w-0">
          <span className="truncate">{accountName(a)}</span>
          {a.main && <MainBadge />}
        </span>
        <span className="flex text-[13px] font-normal text-fg-2 min-w-0">
          {live ? t("play.already") : <Status status={a.status} presence={presence} />}
        </span>
      </span>
    </button>
  );
});
