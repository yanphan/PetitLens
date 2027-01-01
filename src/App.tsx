import { useEffect } from "react";
import { startLive, useApp } from "./stores/app";
import { startUpdates } from "./stores/update";
import { UpdateDialog } from "./features/update/Update";
import { ConfirmDialog } from "./features/records";
import { ImagesStrip, Nav, PageHeader, TitleBar, Toasts } from "./components/shell/Shell";
import { Dialogs } from "./features/sessions/dialogs";
import TodayPage from "./features/dashboard/TodayPage";
import StatsPage from "./features/stats/StatsPage";
import SessionsPage from "./features/sessions/SessionsPage";
import SettingsPage from "./features/settings/SettingsPage";

const TITLES = { today: "Hôm nay", stats: "Thống kê", sessions: "Lượt câu", settings: "Cài đặt" } as const;

export default function App() {
  const tab = useApp((s) => s.tab);
  useEffect(() => { void startLive(); void startUpdates(); }, []);
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Nav />
        <main className="flex min-w-0 flex-1 flex-col">
          <PageHeader title={TITLES[tab]} />
          <ImagesStrip />
          <div className="min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8">
            {tab === "today" && <TodayPage />}
            {tab === "stats" && <StatsPage />}
            {tab === "sessions" && <SessionsPage />}
            {tab === "settings" && <SettingsPage />}
          </div>
        </main>
      </div>
      <Dialogs />
      <UpdateDialog />
      <ConfirmDialog />
      <Toasts />
    </div>
  );
}
