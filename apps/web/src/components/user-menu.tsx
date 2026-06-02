import { api } from "@velx-us/backend/convex/_generated/api";
import { useNavigate } from "@tanstack/react-router";
import { useQuery } from "convex/react";
import { LogOut, Settings, UserCircle } from "lucide-react";

import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { authClient } from "@/lib/auth-client";

import { Button } from "./ui/button";

export default function UserMenu() {
  const navigate = useNavigate();
  const user = useQuery(api.auth.getCurrentUser);

  if (!user) {
    return null;
  }

  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            aria-label="Open account menu"
            className="border-(--app-soft-border) bg-background/50 text-foreground hover:bg-background/75"
            size="icon"
            variant="outline"
          />
        }
      >
        {user.profileImageUrl ? (
          <span className="relative size-5 overflow-hidden rounded-full after:pointer-events-none after:absolute after:inset-0 after:rounded-full after:border after:border-primary/50">
            <img alt="Profile" className="size-full object-cover" src={user.profileImageUrl} />
          </span>
        ) : (
          <UserCircle />
        )}
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        className="w-[min(20rem,calc(100vw-2rem))] min-w-56 border-(--app-soft-border) bg-popover text-popover-foreground"
      >
        <DropdownMenuGroup>
          <DropdownMenuLabel className="flex items-center gap-3">
            {user.profileImageUrl ? (
              <span className="relative size-9 shrink-0 overflow-hidden rounded-full after:pointer-events-none after:absolute after:inset-0 after:rounded-full after:border after:border-primary/50">
                <img alt="Profile" className="size-full object-cover" src={user.profileImageUrl} />
              </span>
            ) : (
              <span className="relative size-9 shrink-0 rounded-full after:pointer-events-none after:absolute after:inset-0 after:rounded-full after:border after:border-(--app-soft-border)">
                <UserCircle className="size-9 text-muted-foreground" />
              </span>
            )}
            <span className="min-w-0 space-y-1">
              <span className="block truncate text-foreground">{user.name}</span>
              <span className="block overflow-hidden text-ellipsis text-muted-foreground">
                {user.email}
              </span>
            </span>
          </DropdownMenuLabel>
          <DropdownMenuSeparator />
          <DropdownMenuItem
            onClick={() => {
              navigate({ to: "/user/settings" });
            }}
          >
            <Settings />
            Account Settings
          </DropdownMenuItem>
          <DropdownMenuItem
            variant="destructive"
            onClick={() => {
              authClient.signOut({
                fetchOptions: {
                  onSuccess: () => {
                    navigate({
                      to: "/user",
                    });
                  },
                },
              });
            }}
          >
            <LogOut />
            Sign Out
          </DropdownMenuItem>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
