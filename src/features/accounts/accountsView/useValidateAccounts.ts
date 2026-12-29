import { useEffect } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type AccountSummary } from "../../../api";
import { qk } from "../../../data";
import { toast } from "../../../ui/Toast";
import { checkedToast } from "../shared";

let validatedThisSession = false;

export function useValidateAccounts(accounts: AccountSummary[], { checkOnMount = true } = {}) {
  const qc = useQueryClient();
  const validate = useMutation({
    mutationFn: async (ids?: number[]) => ({ started: Date.now(), list: await api.accountsValidate(ids) }),
    onSuccess: ({ started, list }, ids) => {
      qc.setQueryData(qk.accounts, list);
      toast(checkedToast(list, started, ids));
    },
  });
  useEffect(() => {
    if (!checkOnMount || validatedThisSession || !accounts.length) return;
    validatedThisSession = true;
    const fresh = accounts.every((a) => a.statusCheckedAt !== null && Date.now() - a.statusCheckedAt < 10 * 60_000);
    if (!fresh) validate.mutate(undefined);
  }, []);
  const checking = validate.isPending ? (validate.variables ?? null) : undefined;
  const isChecking = (id: number) => checking === null || (checking !== undefined && checking.includes(id));
  const runValidate = (ids?: number[]) => {
    if (!validate.isPending && accounts.length) validate.mutate(ids);
  };
  return { checking, isChecking, runValidate };
}
