import { motion } from "framer-motion";
import {
  Activity,
  Code2,
  FolderGit2,
  Headphones,
  History,
  LayoutGrid,
  Lock,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Wrench,
} from "lucide-react";
import React from "react";
import { useI18n } from "../i18n/useI18n";
import { NavCategory, PeerInfo, STUDIO_VERSION } from "../types/studio";

interface NavSidebarProps {
  activeNav: NavCategory;
  onSelectNav: (nav: NavCategory) => void;
  collapsed: boolean;
  onToggleCollapse: () => void;
  username: string;
  avatarDataUrl?: string | null;
  connectedPeer: PeerInfo | null;
  onLock: () => void;
}

export const NavSidebar: React.FC<NavSidebarProps> = React.memo(
  ({
    activeNav,
    onSelectNav,
    collapsed,
    onToggleCollapse,
    username,
    avatarDataUrl,
    connectedPeer,
    onLock,
  }) => {
    const { t } = useI18n();

    const studioItems: Array<{ id: NavCategory; label: string; icon: React.ReactNode; tour?: string }> = [
      { id: "workspace", label: t("navWorkspace"), icon: <LayoutGrid className="w-4 h-4" /> },
      { id: "sync", label: t("navSync"), icon: <FolderGit2 className="w-4 h-4" /> },
      { id: "comms", label: t("navComms"), icon: <Headphones className="w-4 h-4" />, tour: "nav-comms" },
      { id: "vault", label: t("navVault"), icon: <Code2 className="w-4 h-4" /> },
      { id: "timeline", label: t("navTimeline"), icon: <History className="w-4 h-4" /> },
      { id: "devtools", label: t("navDevTools"), icon: <Wrench className="w-4 h-4" /> },
    ];

    const renderButton = (item: { id: NavCategory; label: string; icon: React.ReactNode; tour?: string }) => {
      const active = activeNav === item.id;
      return (
        <button
          key={item.id}
          type="button"
          data-tour={item.tour}
          title={collapsed ? item.label : undefined}
          onClick={() => onSelectNav(item.id)}
          className={`relative w-full h-9 rounded-lg flex items-center transition-colors ${
            collapsed ? "justify-center px-0" : "gap-2.5 px-3"
          } text-[13px] font-medium ${
            active ? "text-studio-accent" : "text-studio-muted hover:text-studio-text"
          }`}
        >
          {active && (
            <motion.div
              layoutId="active-nav-pill"
              transition={{ type: "spring", stiffness: 460, damping: 34 }}
              className="absolute inset-0 rounded-lg bg-studio-accent/12 border border-studio-accent/40 shadow-sm"
            />
          )}
          <span className="relative z-10 shrink-0">{item.icon}</span>
          {!collapsed && <span className="relative z-10 truncate">{item.label}</span>}
        </button>
      );
    };

    return (
      <motion.aside
        data-tour="sidebar"
        animate={{ width: collapsed ? 68 : 232 }}
        transition={{ type: "spring", stiffness: 420, damping: 34 }}
        className="shrink-0 glass-panel border-y-0 border-s-0 flex flex-col p-2.5 select-none overflow-hidden"
      >
        <div className="space-y-4">
          <div className="space-y-1">
            {!collapsed && (
              <div className="px-3 pb-1 font-mono text-[10px] tracking-widest uppercase text-studio-subtle">
                {t("navSectionStudio")}
              </div>
            )}
            {studioItems.map(renderButton)}
          </div>

          <div className="space-y-1 pt-3 border-t border-white/10">
            {!collapsed && (
              <div className="px-3 pb-1 font-mono text-[10px] tracking-widest uppercase text-studio-subtle">
                {t("navSectionSystem")}
              </div>
            )}
            {renderButton({
              id: "settings",
              label: t("navSettings"),
              icon: <Settings className="w-4 h-4" />,
            })}
            {renderButton({
              id: "diagnostics",
              label: t("navDiagnostics"),
              icon: <Activity className="w-4 h-4" />,
            })}
          </div>
        </div>

        {/* Collapse / Expand Button directly ABOVE the bottom divider */}
        <div className="mt-auto pb-2.5">
          <motion.button
            type="button"
            whileTap={{ scale: 0.97 }}
            onClick={onToggleCollapse}
            title={collapsed ? t("expandNav") : t("collapseNav")}
            className={`w-full h-8 rounded-lg glass-card hover:border-studio-accent/40 text-studio-muted hover:text-studio-text flex items-center transition-colors ${
              collapsed ? "justify-center px-0" : "justify-between px-2.5"
            }`}
          >
            {!collapsed && <span className="text-[11.5px] font-medium truncate">{t("collapseNav")}</span>}
            {collapsed ? (
              <PanelLeftOpen className="w-4 h-4 text-studio-accent shrink-0" />
            ) : (
              <PanelLeftClose className="w-4 h-4 shrink-0" />
            )}
          </motion.button>
        </div>

        {/* Clean Bottom Footer: Connection Status, User Profile Card & Version */}
        <div className="space-y-2 pt-3 border-t border-white/10">
          {!collapsed && (
            <div className="px-3 py-2 rounded-xl glass-card">
              <div className="flex items-center gap-1.5 text-[10.5px] text-studio-subtle">
                <span
                  className={`w-1.5 h-1.5 rounded-full ${
                    connectedPeer ? "bg-studio-emerald" : "bg-studio-subtle"
                  }`}
                />
                <span>{connectedPeer ? t("connectedTo") : t("noActivePeer")}</span>
              </div>
              {connectedPeer && (
                <div className="text-[12.5px] font-medium text-studio-text truncate mt-0.5 ltr-isolate">
                  {connectedPeer.displayName || connectedPeer.hostName}
                </div>
              )}
            </div>
          )}

          <div
            className={`py-2 rounded-xl glass-card flex items-center ${
              collapsed ? "justify-center px-0" : "justify-between px-2.5 gap-2"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              {avatarDataUrl ? (
                <img
                  src={avatarDataUrl}
                  alt={username}
                  className="w-7 h-7 rounded-lg object-cover border border-studio-accent/40 shrink-0"
                />
              ) : (
                <div dir="auto" className="w-8 h-8 rounded-lg bg-studio-accent/15 border border-studio-accent/35 text-studio-accent font-sans text-[11.5px] font-bold leading-none tracking-normal flex items-center justify-center shrink-0 select-none">
                  {username.trim().slice(0, 2).toUpperCase()}
                </div>
              )}
              {!collapsed && (
                <span className="text-[12.5px] font-medium text-studio-text truncate">{username}</span>
              )}
            </div>
            {!collapsed && (
              <button
                type="button"
                onClick={onLock}
                title={t("lockStudio")}
                className="p-1.5 rounded-lg hover:bg-studio-crimson/15 text-studio-muted hover:text-studio-crimson transition-colors"
              >
                <Lock className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          <div className="pt-0.5 flex items-center justify-center">
            <span className="font-mono text-[9.5px] tracking-wider uppercase text-studio-subtle ltr-isolate">
              {collapsed ? "v1.0" : STUDIO_VERSION}
            </span>
          </div>
        </div>
      </motion.aside>
    );
  }
);
