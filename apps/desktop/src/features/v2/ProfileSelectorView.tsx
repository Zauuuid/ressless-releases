import { useState } from "react";
import {
  BarChart3,
  FolderOpen,
  Layers,
  MoreHorizontal,
  Pencil,
  Plus,
  Trash2,
} from "lucide-react";
import { motion } from "framer-motion";
import type { LocaleMessages } from "../../i18n/types";
import { darwinSprings } from "../../shared/ui/animation-config";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { Modal } from "../../shared/ui/Surface";
import { V2ContextMenu, type V2ContextMenuItem } from "./V2ContextMenu";
import { LivingEmblemBackdrop } from "./LivingEmblemBackdrop";
import { V2ProfileAvatar } from "./V2ProfileAvatar";
import { V2Empty, V2Title } from "./V2Ui";
import { countPlatforms, pickProfileAvatarUrl } from "./v2Data";
import type { V2Profile } from "./v2Types";

interface ProfileSelectorViewProps {
  copy: LocaleMessages;
  profiles: V2Profile[];
  reducedMotion: boolean;
  backdropMotion: boolean;
  onAddUser: () => void;
  onSelectProfile: (profileId: string) => void;
  onOpenSavedDashboard?: (profileId: string) => void;
  onOpenSavedLayers?: (profileId: string) => void;
  onEditProfile?: (profileId: string) => void;
  onDeleteProfile: (profileId: string) => void;
}

export function ProfileSelectorView({
  copy,
  profiles,
  reducedMotion,
  backdropMotion,
  onAddUser,
  onSelectProfile,
  onOpenSavedDashboard,
  onOpenSavedLayers,
  onEditProfile,
  onDeleteProfile,
}: ProfileSelectorViewProps) {
  const isAr = copy.dir === "rtl";
  const [menuState, setMenuState] = useState<{
    x: number;
    y: number;
    profileId: string;
  } | null>(null);
  const [pendingDeleteId, setPendingDeleteId] = useState<string | null>(null);

  const menuItems: V2ContextMenuItem[] = menuState
    ? [
        {
          id: "open-profile",
          label: copy.v2Flow.openProfile,
          icon: <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />,
          onSelect: () => onSelectProfile(menuState.profileId),
        },
        ...(onOpenSavedDashboard
          ? [
              {
                id: "open-saved-dashboard",
                label: isAr
                  ? "فتح لوحة البيانات ($0)"
                  : "Open Analytics Dashboard ($0)",
                icon: <BarChart3 className="h-3.5 w-3.5" aria-hidden="true" />,
                onSelect: () => onOpenSavedDashboard(menuState.profileId),
              },
            ]
          : []),
        ...(onOpenSavedLayers
          ? [
              {
                id: "open-saved-layers",
                label: isAr ? "آخر الروابط" : "Last connections",
                icon: <Layers className="h-3.5 w-3.5" aria-hidden="true" />,
                onSelect: () => onOpenSavedLayers(menuState.profileId),
              },
            ]
          : []),
        ...(onEditProfile
          ? [
              {
                id: "edit-profile",
                label: copy.v2Flow.editAccountsButton,
                icon: <Pencil className="h-3.5 w-3.5" aria-hidden="true" />,
                onSelect: () => onEditProfile(menuState.profileId),
              },
            ]
          : []),
        {
          id: "delete-profile",
          label: copy.v2Flow.deleteProfile,
          icon: <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />,
          danger: true,
          onSelect: () => setPendingDeleteId(menuState.profileId),
        },
      ]
    : [];
  const pendingDelete = profiles.find((p) => p.id === pendingDeleteId);

  const [greeting, brand] = copy.v2Flow.welcomeBack.split(/ (?=RessLess$)/);

  return (
    <div className="relative h-full w-full" data-testid="v2-profile-selector">
      <LivingEmblemBackdrop moving={backdropMotion} />

      <div className="v2-on-liquid relative flex h-full flex-col gap-5 overflow-y-auto px-11 py-8">
        <div className="flex min-h-52 flex-col items-start justify-center gap-6">
          <h2 className="font-display font-bold text-foreground">
            <span className="block text-4xl leading-tight">{greeting}</span>{" "}
            <span className="block text-7xl leading-none tracking-tight text-primary">
              {brand}
            </span>
          </h2>
          <Button
            variant="primary"
            className="px-7"
            onClick={onAddUser}
            leftIcon={<Plus className="h-4 w-4" aria-hidden="true" />}
          >
            {copy.v2Flow.addUserLabel}
          </Button>
        </div>

        <section className="flex flex-col gap-5">
          <div>
            <V2Title>{isAr ? "ملفات التحقيق" : "Your Profiles"}</V2Title>
            <p className="mt-1 text-sm text-muted-foreground">
              {profiles.length > 0
                ? copy.v2Flow.rightClickHint
                : copy.v2Flow.selectProfileHint}
            </p>
          </div>

          {profiles.length === 0 && (
            <V2Empty
              className="v2-card min-h-52 rounded-2xl"
              icon={<FolderOpen />}
              title={isAr ? "لا توجد ملفات بعد" : "No profiles yet"}
              hint={
                isAr
                  ? "أضف أول شخص وحساباته، وبيظهر هنا وفي الشريط الجانبي."
                  : "Add a person and their accounts. They will appear here and in the sidebar."
              }
            />
          )}

          <div className="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-6 gap-y-8">
            {profiles.map((profile, idx) => {
              const { ig, tt } = countPlatforms(profile.accounts);
              const badge = [ig > 0 && `${ig} IG`, tt > 0 && `${tt} TT`]
                .filter(Boolean)
                .join(" · ");

              return (
                <motion.div
                  key={profile.id}
                  initial={reducedMotion ? false : { opacity: 0, y: 12 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ ...darwinSprings.smooth, delay: idx * 0.04 }}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    setMenuState({
                      x: e.clientX,
                      y: e.clientY,
                      profileId: profile.id,
                    });
                  }}
                  className="group min-w-0"
                >
                  <motion.button
                    type="button"
                    whileTap={{ scale: 0.98 }}
                    transition={darwinSprings.snappy}
                    onClick={() => onSelectProfile(profile.id)}
                    aria-label={profile.name}
                    className="block w-full cursor-pointer rounded-xl transition-[filter] duration-200 group-hover:brightness-115"
                  >
                    <V2ProfileAvatar
                      avatarUrl={
                        profile.avatarUrl ??
                        pickProfileAvatarUrl(profile.accounts)
                      }
                      initial={profile.avatarInitial}
                      tint={profile.avatarTint}
                      alt={profile.name}
                      sizeClass="aspect-square w-full rounded-xl"
                      textClass="font-display text-7xl font-bold text-foreground"
                    />
                  </motion.button>

                  <div className="mt-3 flex items-start gap-1">
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-base font-semibold text-foreground">
                        <bdi>{profile.name}</bdi>
                      </div>
                      <div className="text-sm text-muted-foreground">
                        <Ltr>{badge || "0"}</Ltr>
                      </div>
                    </div>
                    <Button
                      variant="icon"
                      size="sm"
                      aria-label={`${copy.v2Flow.moreOptions}: ${profile.name}`}
                      title={copy.v2Flow.moreOptions}
                      onClick={(e) => {
                        const box = e.currentTarget.getBoundingClientRect();
                        setMenuState({
                          x: box.left,
                          y: box.bottom + 6,
                          profileId: profile.id,
                        });
                      }}
                    >
                      <MoreHorizontal className="h-4 w-4" aria-hidden="true" />
                    </Button>
                    <Button
                      variant="icon"
                      size="sm"
                      aria-label={`${copy.v2Flow.deleteProfile}: ${profile.name}`}
                      title={copy.v2Flow.deleteProfile}
                      className="hover:bg-danger/12 hover:text-danger"
                      onClick={() => setPendingDeleteId(profile.id)}
                    >
                      <Trash2 className="h-4 w-4" aria-hidden="true" />
                    </Button>
                  </div>
                </motion.div>
              );
            })}
          </div>
        </section>
      </div>

      <V2ContextMenu
        open={menuState !== null}
        x={menuState?.x ?? 0}
        y={menuState?.y ?? 0}
        dir={copy.dir}
        items={menuItems}
        onClose={() => setMenuState(null)}
      />

      <Modal
        open={pendingDelete !== undefined}
        onClose={() => setPendingDeleteId(null)}
        ariaLabel={copy.v2Flow.deleteProfile}
        size="sm"
        scopeClassName="v2-theme"
        className="rounded-2xl"
        testId="v2-delete-profile-modal"
      >
        <h3 className="text-base font-semibold">
          {copy.v2Flow.deleteProfile}: <bdi>{pendingDelete?.name}</bdi>
        </h3>
        <p className="text-xs text-muted-foreground">
          {copy.v2Flow.deleteProfileConfirm}
        </p>
        <div className="mt-2 grid grid-cols-2 gap-2">
          <Button size="lg" onClick={() => setPendingDeleteId(null)}>
            {copy.v2Flow.cancel}
          </Button>
          <Button
            size="lg"
            variant="destructive"
            data-testid="v2-delete-profile-confirm"
            onClick={() => {
              if (pendingDelete) onDeleteProfile(pendingDelete.id);
              setPendingDeleteId(null);
            }}
          >
            {copy.v2Flow.deleteProfile}
          </Button>
        </div>
      </Modal>
    </div>
  );
}
