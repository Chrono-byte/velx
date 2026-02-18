import { api } from "@velx-us/backend/convex/_generated/api";
import { useForm } from "@tanstack/react-form";
import { useNavigate } from "@tanstack/react-router";
import { useMutation, useQuery } from "convex/react";
import { useState } from "react";
import { toast } from "sonner";
import z from "zod";

import { authClient } from "@/lib/auth-client";

import { Button } from "./ui/button";
import { Input } from "./ui/input";
import { Label } from "./ui/label";

export default function SignUpForm({ onSwitchToSignIn }: { onSwitchToSignIn: () => void }) {
  const navigate = useNavigate({
    from: "/",
  });
  const reserveSignupCode = useMutation(api.signupCodes.reserve);
  const releaseSignupCode = useMutation(api.signupCodes.release);
  const finalizeSignupCode = useMutation(api.signupCodes.finalize);
  const [codeToCheck, setCodeToCheck] = useState<string>("");
  const [checkNonce, setCheckNonce] = useState(0);
  const codeCheck = useQuery(
    api.signupCodes.check,
    codeToCheck && checkNonce > 0 ? { code: codeToCheck } : "skip",
  );

  const form = useForm({
    defaultValues: {
      email: "",
      password: "",
      name: "",
      signupCode: "",
    },
    onSubmit: async ({ value }) => {
      let reservationToken = "";

      try {
        const reservation = await reserveSignupCode({ code: value.signupCode });
        reservationToken = reservation.reservationToken;
      } catch (error) {
        toast.error(error instanceof Error ? error.message : "Invalid signup code");
        return;
      }

      await authClient.signUp.email(
        {
          email: value.email,
          password: value.password,
          name: value.name,
        },
        {
          onSuccess: () => {
            void finalizeSignupCode({ reservationToken }).catch((error) => {
              toast.error(
                error instanceof Error ? error.message : "Failed to finalize signup code",
              );
            });
            navigate({
              to: "/user",
            });
            toast.success("Sign up successful");
          },
          onError: (error) => {
            void releaseSignupCode({ reservationToken });
            toast.error(error.error.message || error.error.statusText);
          },
        },
      );
    },
    validators: {
      onSubmit: z.object({
        name: z.string().min(2, "Name must be at least 2 characters"),
        email: z.email("Invalid email address"),
        password: z.string().min(8, "Password must be at least 8 characters"),
        signupCode: z
          .string()
          .trim()
          .min(6, "Signup code is required")
          .max(32, "Signup code looks invalid"),
      }),
    },
  });

  return (
    <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-200 mx-auto mt-8 w-full max-w-md rounded-2xl p-6">
      <h1 className="[font-family:var(--font-display)] mb-6 text-center text-3xl text-foreground">
        Create account
      </h1>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          e.stopPropagation();
          form.handleSubmit();
        }}
        className="space-y-4"
      >
        <div>
          <form.Field name="signupCode">
            {(field) => (
              <div className="space-y-2">
                <Label className="text-foreground" htmlFor={field.name}>
                  Signup code
                </Label>
                <div className="flex gap-2">
                  <Input
                    className="border-[var(--app-soft-border)] bg-background/70 text-foreground"
                    id={field.name}
                    name={field.name}
                    value={field.state.value}
                    onBlur={field.handleBlur}
                    onChange={(e) => field.handleChange(e.target.value)}
                  />
                  <Button
                    type="button"
                    className="border border-[var(--app-soft-border)] bg-background/35 px-3 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
                    onClick={() => {
                      const code = field.state.value.trim();
                      setCodeToCheck(code);
                      setCheckNonce((value) => value + 1);
                    }}
                  >
                    Check
                  </Button>
                </div>
                {checkNonce > 0 ? (
                  <p
                    className={`text-xs ${codeCheck?.valid ? "text-emerald-300" : "text-rose-300"}`}
                  >
                    {codeCheck === undefined
                      ? "Checking code..."
                      : codeCheck.valid
                        ? "Code is valid"
                        : codeCheck.reason === "used"
                          ? "Code already used"
                          : codeCheck.reason === "expired"
                            ? "Code expired"
                            : codeCheck.reason === "reserved"
                              ? "Code is being used by someone else"
                              : "Code not valid"}
                  </p>
                ) : null}
                {field.state.meta.errors.map((error) => (
                  <p key={error?.message} className="text-sm text-destructive">
                    {error?.message}
                  </p>
                ))}
              </div>
            )}
          </form.Field>
        </div>

        <div>
          <form.Field name="name">
            {(field) => (
              <div className="space-y-2">
                <Label className="text-foreground" htmlFor={field.name}>
                  Name
                </Label>
                <Input
                  className="border-[var(--app-soft-border)] bg-background/70 text-foreground"
                  id={field.name}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(e) => field.handleChange(e.target.value)}
                />
                {field.state.meta.errors.map((error) => (
                  <p key={error?.message} className="text-sm text-destructive">
                    {error?.message}
                  </p>
                ))}
              </div>
            )}
          </form.Field>
        </div>

        <div>
          <form.Field name="email">
            {(field) => (
              <div className="space-y-2">
                <Label className="text-foreground" htmlFor={field.name}>
                  Email
                </Label>
                <Input
                  className="border-[var(--app-soft-border)] bg-background/70 text-foreground"
                  id={field.name}
                  name={field.name}
                  type="email"
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(e) => field.handleChange(e.target.value)}
                />
                {field.state.meta.errors.map((error) => (
                  <p key={error?.message} className="text-sm text-destructive">
                    {error?.message}
                  </p>
                ))}
              </div>
            )}
          </form.Field>
        </div>

        <div>
          <form.Field name="password">
            {(field) => (
              <div className="space-y-2">
                <Label className="text-foreground" htmlFor={field.name}>
                  Password
                </Label>
                <Input
                  className="border-[var(--app-soft-border)] bg-background/70 text-foreground"
                  id={field.name}
                  name={field.name}
                  type="password"
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(e) => field.handleChange(e.target.value)}
                />
                {field.state.meta.errors.map((error) => (
                  <p key={error?.message} className="text-sm text-destructive">
                    {error?.message}
                  </p>
                ))}
              </div>
            )}
          </form.Field>
        </div>

        <form.Subscribe>
          {(state) => (
            <Button
              type="submit"
              className="w-full border border-primary bg-primary font-semibold uppercase tracking-[0.11em] text-primary-foreground hover:bg-primary/90"
              disabled={!state.canSubmit || state.isSubmitting}
            >
              {state.isSubmitting ? "Submitting..." : "Sign Up"}
            </Button>
          )}
        </form.Subscribe>
      </form>

      <div className="mt-4 text-center">
        <Button
          variant="link"
          onClick={onSwitchToSignIn}
          className="text-muted-foreground uppercase tracking-[0.08em] hover:text-primary"
        >
          Already have an account? Sign In
        </Button>
      </div>
    </div>
  );
}
