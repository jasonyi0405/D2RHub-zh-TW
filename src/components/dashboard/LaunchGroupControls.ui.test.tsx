import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { AccountMeta, LaunchGroup } from "../../store/types";
import { FavoriteLaunchGroups } from "./FavoriteLaunchGroups";
import { LaunchGroupPanel } from "./LaunchGroupPanel";
import { toggleFavoriteLaunchGroupId } from "../../utils/launchGroups";

const readyAccount: AccountMeta = {
  id: "account-1",
  display_name: "一号账号",
  mod_args: "",
  created_at: "2026-08-31T00:00:00Z",
  last_launched_at: null,
  last_reset_at: null,
  initialized: true,
  order: 0,
  is_running: false,
  auth_mode: "token",
  region: "KR",
};

const group: LaunchGroup = {
  id: "group-1",
  name: "刷符文",
  account_ids: [readyAccount.id],
  members: [{
    account_id: readyAccount.id,
    mod_args: "",
    position_preset_id: null,
    position_configured: true,
    graphics_configured: true,
    resolution: "1280x720",
    fps: 60,
  }],
};

afterEach(cleanup);

describe("launch group controls", () => {
  it("adds a sixth star, blocks a seventh, and permits replacing a removed favorite", () => {
    const groups = Array.from({ length: 7 }, (_, index) => ({ ...group, id: `group-${index}`, name: `方案${index + 1}` }));
    function Harness() {
      const [favorites, setFavorites] = useState(groups.slice(0, 5).map(item => item.id));
      return <LaunchGroupPanel groups={groups} accounts={[readyAccount]} config={null} favoriteGroupIds={favorites}
        onClose={vi.fn()} onLaunch={vi.fn()} onCreate={vi.fn()} onEdit={vi.fn()}
        onToggleFavorite={item => setFavorites(current => toggleFavoriteLaunchGroupId(groups, current, item.id))} />;
    }
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "设为常用启动方案“方案6”" }));
    expect(screen.getByRole("button", { name: "取消常用启动方案“方案6”" })).toHaveProperty("disabled", false);
    expect(screen.getByRole("button", { name: "设为常用启动方案“方案7”" })).toHaveProperty("disabled", true);
    fireEvent.click(screen.getByRole("button", { name: "取消常用启动方案“方案1”" }));
    fireEvent.click(screen.getByRole("button", { name: "设为常用启动方案“方案7”" }));
    expect(screen.getByRole("button", { name: "取消常用启动方案“方案7”" })).toBeTruthy();
  });
  it("launches legacy schemes with account defaults", () => {
    const onEdit = vi.fn();
    const onLaunch = vi.fn();
    render(
      <LaunchGroupPanel
        groups={[group]}
        accounts={[readyAccount]}
        config={null}
        onClose={vi.fn()}
        onLaunch={onLaunch}
        onCreate={vi.fn()}
        onEdit={onEdit}
        onToggleFavorite={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: `启动 ${group.name}` }));
    expect(onLaunch).toHaveBeenCalledWith(group);
    expect(onEdit).not.toHaveBeenCalled();
  });

  it("adds and removes a scheme from the main action bar through the star control", () => {
    const onToggleFavorite = vi.fn();
    const { rerender } = render(
      <LaunchGroupPanel
        groups={[group]}
        accounts={[readyAccount]}
        config={null}
        onClose={vi.fn()}
        onLaunch={vi.fn()}
        onCreate={vi.fn()}
        onEdit={vi.fn()}
        onToggleFavorite={onToggleFavorite}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: `设为常用启动方案“${group.name}”` }));
    expect(onToggleFavorite).toHaveBeenLastCalledWith(group);

    rerender(
      <LaunchGroupPanel
        groups={[group]}
        accounts={[readyAccount]}
        config={null}
        favoriteGroupIds={[group.id]}
        onClose={vi.fn()}
        onLaunch={vi.fn()}
        onCreate={vi.fn()}
        onEdit={vi.fn()}
        onToggleFavorite={onToggleFavorite}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: `取消常用启动方案“${group.name}”` }));
    expect(onToggleFavorite).toHaveBeenLastCalledWith(group);
  });

  it("keeps an unavailable favorite visible but prevents direct launch", () => {
    const onLaunch = vi.fn();
    render(
      <FavoriteLaunchGroups
        groups={[group]}
        favoriteGroupIds={[group.id]}
        accounts={[{ ...readyAccount, initialized: false }]}
        config={null}
        onLaunch={onLaunch}
        onToggleFavorite={vi.fn()}
      />,
    );

    const favorite = screen.getByRole("button", { name: group.name });
    expect(favorite).toHaveProperty("disabled", true);
    fireEvent.click(favorite);
    expect(onLaunch).not.toHaveBeenCalled();
  });

  it("opens a direct favorite picker from the plus without opening the launch-scheme panel", () => {
    const onToggleFavorite = vi.fn();
    render(
      <FavoriteLaunchGroups
        groups={[group]}
        favoriteGroupIds={[]}
        accounts={[readyAccount]}
        config={null}
        onLaunch={vi.fn()}
        onToggleFavorite={onToggleFavorite}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "添加常用方案" }));
    fireEvent.click(screen.getByRole("menuitem", { name: /刷符文/ }));
    expect(onToggleFavorite).toHaveBeenCalledWith(group);
  });
});
