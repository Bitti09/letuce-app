import { useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { BookOpen, Flame, PenLine, Shield, Sparkles, Wand2 } from "lucide-react";
import { icon, ListGroup, ListRow, Page, Skeleton, Switch, Tab, TabList, Tabs } from "@lettuceai/crisp";
import type { SettingsAgentSkillsSettings } from "@/api/generated/bindings";
import { queryKeys } from "@/api/query-keys";
import { FailureState } from "@/shared/ui/FailureState";
import { useSettingsApi, useSettingsLayout } from "../data";
import { useSettingsWrite } from "../use-settings-write";

type SkillKey = keyof SettingsAgentSkillsSettings;
type TabId = "normal" | "erotic" | "spicy";

const normalSkills: readonly { key: SkillKey; icon: typeof Wand2; title: string; body: string }[] = [
  { key: "greeting_writer", icon: PenLine, title: "greetingWriter", body: "greetingWriterBody" },
  { key: "lorebook_entries", icon: BookOpen, title: "lorebookEntries", body: "lorebookEntriesBody" },
  { key: "cut_ai_slop", icon: Sparkles, title: "cutAiSlop", body: "cutAiSlopBody" },
];

function LoadingRows() {
  const { t } = useTranslation("settings");
  return (
    <div className="space-y-7" role="status" aria-label={t("agentSkills.loading")}>
      {[2, 2, 1].map((count, index) => (
        <ListGroup key={index}>
          {Array.from({ length: count }, (_, row) => (
            <ListRow key={row} title={<Skeleton className="h-5 w-40" />} description={<Skeleton className="h-4 w-64 max-w-full" />} />
          ))}
        </ListGroup>
      ))}
    </div>
  );
}

export function AgentSkillsPage() {
  const { t } = useTranslation("settings");
  const api = useSettingsApi();
  const { phone, back } = useSettingsLayout();
  const navigate = useNavigate();
  const main = useRef<HTMLElement>(null);
  const search = useSearch({ from: "/settings/$section" });
  const tab: TabId = search.agentSkillsTab ?? "normal";
  const [busy, setBusy] = useState(false);
  const settings = useQuery({ queryKey: queryKeys.settings.detail(), queryFn: () => api.call("settingsGet") });
  const write = useSettingsWrite(api);
  const value = settings.data?.global.agent_skills;
  const pureMode = settings.data?.global.pure_mode ?? "standard";
  const pureOff = pureMode === "off";

  const changeTab = (next: string) => {
    void navigate({
      to: "/settings/$section",
      params: { section: "agentSkills" },
      search: { agentSkillsTab: next as TabId },
      replace: true,
      resetScroll: false,
    });
    main.current?.scrollTo({ top: 0 });
  };
  const change = async (patch: Partial<SettingsAgentSkillsSettings>) => {
    setBusy(true);
    try {
      return await write((current) => ({
        section: "agent_skills",
        value: { ...current.global.agent_skills, ...patch },
      }));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Page
      mainRef={main}
      title={t("sections.agentSkills.title")}
      meta={phone ? undefined : t("sections.agentSkills.subtitle")}
      {...back}
      contentClassName="max-w-3xl space-y-7"
      filters={
        <Tabs value={tab} onChange={changeTab}>
          <TabList aria-label={t("agentSkills.tabsLabel")}>
            <Tab value="normal" icon={phone ? undefined : <Wand2 size={icon.md} />}>{t("agentSkills.tabs.normal")}</Tab>
            <Tab value="erotic" icon={phone ? undefined : <Flame size={icon.md} />}>{t("agentSkills.tabs.erotic")}</Tab>
            <Tab value="spicy" icon={phone ? undefined : <Flame size={icon.md} />}>{t("agentSkills.tabs.spicy")}</Tab>
          </TabList>
        </Tabs>
      }
    >
      {settings.isError && <FailureState error={settings.error} onRetry={() => void settings.refetch()} />}
      {!value ? (
        settings.isError ? null : <LoadingRows />
      ) : tab === "normal" ? (
        <ListGroup label={t("agentSkills.normalGroup")}>
          {normalSkills.map(({ key, icon: Icon, title, body }) => (
            <ListRow
              key={key}
              icon={<Icon size={icon.lg} />}
              title={t(`agentSkills.${title}`)}
              description={t(`agentSkills.${body}`)}
              trailing={
                <Switch
                  checked={value[key]}
                  disabled={busy}
                  aria-label={t(`agentSkills.${title}`)}
                  onChange={(checked) => void change({ [key]: checked })}
                />
              }
            />
          ))}
        </ListGroup>
      ) : tab === "erotic" ? (
        <div className="space-y-7">
          <ListGroup label={t("agentSkills.eroticGroup")}>
            <ListRow
              icon={<Flame size={icon.lg} />}
              title={t("agentSkills.nsfwEnhancer")}
              description={pureOff ? t("agentSkills.nsfwEnhancerBody") : t("agentSkills.nsfwEnhancerRequiresPureOff")}
              trailing={
                <Switch
                  checked={value.nsfw_enhancer && pureOff}
                  disabled={busy || !pureOff}
                  aria-label={t("agentSkills.nsfwEnhancer")}
                  onChange={(checked) => void change({ nsfw_enhancer: checked })}
                />
              }
            />
          </ListGroup>
          <ListGroup label={t("agentSkills.safetyGroup")}>
            <ListRow
              icon={<Shield size={icon.lg} />}
              title={t("agentSkills.refusalGuard")}
              description={t("agentSkills.refusalGuardBody")}
              trailing={
                <Switch
                  checked={value.refusal_guard}
                  disabled={busy}
                  aria-label={t("agentSkills.refusalGuard")}
                  onChange={(checked) => void change({ refusal_guard: checked })}
                />
              }
            />
          </ListGroup>
        </div>
      ) : (
        <ListGroup>
          <ListRow
            icon={<Flame size={icon.lg} />}
            title={t("agentSkills.spicyComingSoonTitle")}
            description={t("agentSkills.spicyComingSoonBody")}
          />
        </ListGroup>
      )}
    </Page>
  );
}
