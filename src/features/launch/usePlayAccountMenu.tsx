import { useMemo, useState, type MouseEvent } from "react";
import type { AccountSummary } from "../../api";
import { useInstances, useVault } from "../../data";
import { AccountMenu, type MenuAt } from "../accounts/AccountMenu";
import { useSignOutOthers } from "../accounts/accountsView/useSignOutOthers";
import { useValidateAccounts } from "../accounts/accountsView/useValidateAccounts";
import { useRemoveAccounts } from "../accounts/shared";
import { isLive } from "./Running";

export function usePlayAccountMenu(
  accounts: AccountSummary[],
  picked: number[],
  onPicked: (ids: number[]) => void,
  onPlay: (ids: number[]) => void = onPicked,
  eligible = accounts,
) {
  const [at, setAt] = useState<MenuAt | null>(null);
  const instances = useInstances().data;
  const live = useMemo(() => new Map((instances ?? []).filter(isLive).map((i) => [i.accountId, i])), [instances]);
  const byId = useMemo(() => new Map(accounts.map((a) => [a.id, a])), [accounts]);
  const signOut = useSignOutOthers(useVault().data!.mode);
  const removing = useRemoveAccounts(accounts, (ids) => onPicked(picked.filter((id) => !ids.includes(id))));
  const { runValidate } = useValidateAccounts(accounts, { checkOnMount: false });
  const selectable = new Set(eligible.filter((a) => a.status === "valid").map((a) => a.id));
  const selection = picked.filter((id) => selectable.has(id));
  const canLaunch = (id: number) => selectable.has(id) && !live.has(id);

  return {
    live,
    setAt,
    menu: (
      <>
        <AccountMenu
          at={at}
          account={at ? byId.get(at.id) : undefined}
          selection={selection}
          byId={byId}
          live={live}
          canLaunch={canLaunch}
          onClose={() => setAt(null)}
          onLaunch={(ids) => onPlay(ids.filter(canLaunch))}
          onValidate={runValidate}
          onSignOut={signOut.ask}
          onRemove={removing.ask}
        />
        {removing.dialogs}
        {signOut.dialog}
      </>
    ),
  };
}

export function openAccountMenu(e: MouseEvent<HTMLElement>, id: number, setAt: (at: MenuAt) => void) {
  e.preventDefault();
  setAt({ id, x: e.clientX, y: e.clientY, from: e.currentTarget });
}
