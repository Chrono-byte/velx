import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";

export type LinkFormState = {
  folderPath: string;
  slug: string;
  destinationUrl: string;
  statusCode: 307 | 308;
  enabled: boolean;
};

export const initialLinkForm: LinkFormState = {
  folderPath: "go",
  slug: "",
  destinationUrl: "",
  statusCode: 307,
  enabled: true,
};

export function normalizeFoldersInput(value: string): string[] {
  return value
    .split("/")
    .map((segment) => segment.trim())
    .filter(Boolean);
}

const defaultInputClassName =
  "h-11 rounded-xl border border-(--app-soft-border) bg-background/70 px-3 text-sm text-foreground";

export function LinkEditorFields({
  form,
  onChange,
  includeStatusCode = false,
  inputClassName = defaultInputClassName,
  checkboxClassName,
}: {
  form: LinkFormState;
  onChange: (form: LinkFormState) => void;
  includeStatusCode?: boolean;
  inputClassName?: string;
  checkboxClassName?: string;
}) {
  const textField = (
    name: "folderPath" | "slug" | "destinationUrl",
    label: string,
    placeholder: string,
  ) => (
    <Label className={`grid gap-1 text-sm ${name === "destinationUrl" ? "sm:col-span-2" : ""}`}>
      <span className="text-xs font-semibold text-muted-foreground">{label}</span>
      <Input
        className={inputClassName}
        value={form[name]}
        onChange={(event) => onChange({ ...form, [name]: event.target.value })}
        placeholder={placeholder}
        required
      />
    </Label>
  );

  return (
    <>
      {textField("folderPath", "Folders", "go/team")}
      {textField("slug", "Slug", "my-link")}
      {textField("destinationUrl", "Destination URL", "https://example.com")}
      {includeStatusCode ? (
        <Label className="grid gap-1 text-sm">
          <span className="text-xs font-semibold text-muted-foreground">Status</span>
          <Select
            className={inputClassName}
            value={String(form.statusCode)}
            onChange={(event) =>
              onChange({ ...form, statusCode: event.target.value === "308" ? 308 : 307 })
            }
          >
            <option value="307">307 Temporary</option>
            <option value="308">308 Permanent</option>
          </Select>
        </Label>
      ) : null}
      <Label className="flex items-center gap-2 text-sm text-muted-foreground">
        <Checkbox
          className={checkboxClassName}
          checked={form.enabled}
          onCheckedChange={(enabled) => onChange({ ...form, enabled })}
        />
        <span className="text-xs font-semibold">Enabled</span>
      </Label>
    </>
  );
}
