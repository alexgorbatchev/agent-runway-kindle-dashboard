import {
  Alert,
  AlertDescription,
  AlertTitle,
  Badge,
  Button,
  ButtonGroup,
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
  Checkbox,
  Container,
  ErrorAlert,
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  Heading,
  Input,
  Spinner,
  Stack,
  Text,
  ThemeToggle,
} from "@alexgorbatchev/shadcn";
import { CheckCircle2Icon, CircleAlertIcon, EyeIcon, EyeOffIcon, RotateCcwIcon, WifiIcon, XIcon } from "lucide-react";
import { useEffect, useId, useState, type FormEvent, type ReactElement } from "react";
import {
  formatTimeoutMinutes,
  validateConnectInput,
  type IActionResponse,
  type IConnectPayload,
  type IPortalStatus,
  type IScannedNetwork,
} from "../portalTypes";
import { NetworkList } from "./NetworkList";

export interface IWifiSetupAppProps {
  readonly initialStatus?: IPortalStatus;
}

type CompletionState =
  | { readonly kind: "idle" }
  | { readonly kind: "connected"; readonly ssid: string; readonly message: string }
  | { readonly kind: "cancelled"; readonly message: string };

async function fetchPortalStatus(): Promise<IPortalStatus> {
  const response = await fetch("/api/status", { cache: "no-store" });
  if (!response.ok) {
    throw new Error(`Setup server returned HTTP ${response.status}.`);
  }
  return (await response.json()) as IPortalStatus;
}

export function WifiSetupApp({ initialStatus }: IWifiSetupAppProps): ReactElement {
  const formId = useId();
  const [status, setStatus] = useState<IPortalStatus | null>(initialStatus ?? null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [ssid, setSsid] = useState(initialStatus?.lastError?.ssid ?? "");
  const [password, setPassword] = useState("");
  const [secured, setSecured] = useState(true);
  const [showPassword, setShowPassword] = useState(false);
  const [validationError, setValidationError] = useState<string | null>(null);
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [completion, setCompletion] = useState<CompletionState>({ kind: "idle" });

  useEffect(() => {
    if (initialStatus) {
      return;
    }
    let cancelled = false;
    void fetchPortalStatus()
      .then((data) => {
        if (!cancelled) {
          setStatus(data);
          const failedSsid = data.lastError?.ssid;
          if (failedSsid) {
            setSsid((current) => (current.trim().length === 0 ? failedSsid : current));
          }
        }
      })
      .catch((error: unknown) => {
        if (!cancelled) {
          setLoadError(error instanceof Error ? error.message : "Could not reach the Kindle setup server.");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [initialStatus]);

  async function handleReload(): Promise<void> {
    setLoadError(null);
    try {
      const data = await fetchPortalStatus();
      setStatus(data);
    } catch (error: unknown) {
      setLoadError(error instanceof Error ? error.message : "Could not reach the Kindle setup server.");
    }
  }

  function handleSelectNetwork(network: IScannedNetwork): void {
    setSsid(network.ssid);
    setSecured(network.secured);
    if (!network.secured) {
      setPassword("");
    }
    setValidationError(null);
    setSubmitError(null);
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>): Promise<void> {
    event.preventDefault();
    setSubmitError(null);

    const error = validateConnectInput(ssid, password, secured);
    if (error) {
      setValidationError(error);
      return;
    }

    setValidationError(null);
    setSubmitting(true);
    try {
      const payload: IConnectPayload = {
        ssid: ssid.trim(),
        password: secured ? password : "",
        secured,
      };
      const response = await fetch("/api/connect", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      const data = (await response.json()) as IActionResponse;
      if (!response.ok || !data.ok) {
        setSubmitError(data.message || "Could not save Wi-Fi credentials.");
        return;
      }
      setCompletion({
        kind: "connected",
        ssid: payload.ssid,
        message: data.message,
      });
    } catch {
      setSubmitError("Lost connection to the Kindle setup hotspot. Reconnect and try again.");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCancel(): Promise<void> {
    setSubmitError(null);
    setCancelling(true);
    try {
      const response = await fetch("/api/cancel", { method: "POST" });
      const data = (await response.json()) as IActionResponse;
      setCompletion({
        kind: "cancelled",
        message: data.message || "Setup cancelled. Returning to normal Wi-Fi mode.",
      });
    } catch {
      setSubmitError("Could not cancel setup. You can disconnect and wait for the hotspot timeout.");
    } finally {
      setCancelling(false);
    }
  }

  const pageHeader = (
    <Stack direction="horizontal" align="center" justify="between" gap="control" wrap>
      <Stack gap="none">
        <Heading level={1} size="lg">
          Kindle Wi-Fi Setup
        </Heading>
        <Text tone="muted" size="sm">
          Agent Runway e-ink dashboard
        </Text>
      </Stack>
      <ThemeToggle density="compact" spacing={0} />
    </Stack>
  );

  if (completion.kind === "connected") {
    return (
      <Stack
        data-testid="WifiSetupApp"
        height="min-viewport"
        align="center"
        render={<main aria-label="Kindle Wi-Fi setup" />}
      >
        <Container width="sm" padding="panel">
          <Stack gap="section">
            {pageHeader}
            <Card role="region" aria-label="Wi-Fi connection status">
              <CardHeader>
                <CardTitle>
                  <h2>Connecting Kindle to {completion.ssid}</h2>
                </CardTitle>
                <CardDescription>{completion.message}</CardDescription>
              </CardHeader>
              <CardContent>
                <Alert variant="success">
                  <CheckCircle2Icon aria-hidden="true" />
                  <AlertDescription>
                    Your phone will disconnect from the Kindle hotspot now. Watch the e-ink screen for the refreshed
                    dashboard.
                  </AlertDescription>
                </Alert>
              </CardContent>
            </Card>
          </Stack>
        </Container>
      </Stack>
    );
  }

  if (completion.kind === "cancelled") {
    return (
      <Stack
        data-testid="WifiSetupApp"
        height="min-viewport"
        align="center"
        render={<main aria-label="Kindle Wi-Fi setup" />}
      >
        <Container width="sm" padding="panel">
          <Stack gap="section">
            {pageHeader}
            <Card role="region" aria-label="Wi-Fi setup closed">
              <CardHeader>
                <CardTitle>
                  <h2>Wi-Fi setup closed</h2>
                </CardTitle>
                <CardDescription>{completion.message}</CardDescription>
              </CardHeader>
            </Card>
          </Stack>
        </Container>
      </Stack>
    );
  }

  const isRetryingFailedSsid = Boolean(
    status?.lastError && ssid.trim() === status.lastError.ssid && password.length === 0,
  );
  const isKnownSelectedSsid = Boolean(status?.savedNetworks.includes(ssid.trim()));

  const nearbyNetworksCard = status ? (
    <Card role="region" aria-label="Nearby Wi-Fi networks">
      <CardHeader>
        <CardTitle>
          <h2>Nearby networks</h2>
        </CardTitle>
        <CardDescription>Tap a network to prefill its name, or enter any hidden SSID below.</CardDescription>
      </CardHeader>
      <CardContent>
        <NetworkList networks={status.networks} selectedSsid={ssid} onSelect={handleSelectNetwork} />
      </CardContent>
    </Card>
  ) : null;

  const credentialsCard = (
    <Card role="region" aria-label="Wi-Fi credentials">
      <CardHeader>
        <CardTitle>
          <h2>Connect to Wi-Fi</h2>
        </CardTitle>
        <CardDescription>
          Credentials are saved to Kindle&apos;s encrypted Wi-Fi store and used on future wakes.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form
          id={`${formId}-wifi`}
          aria-label="Wi-Fi network credentials"
          onSubmit={(event) => {
            void handleSubmit(event);
          }}
        >
          <FieldGroup>
            <Field data-invalid={validationError !== null || undefined}>
              <FieldLabel htmlFor={`${formId}-ssid`}>Network name (SSID)</FieldLabel>
              <Input
                id={`${formId}-ssid`}
                name="ssid"
                value={ssid}
                onValueChange={(value) => {
                  setSsid(value);
                  setValidationError(null);
                }}
                placeholder="Office Wi-Fi"
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
                required
              />
            </Field>

            <Field orientation="horizontal">
              <Checkbox
                id={`${formId}-secured`}
                checked={secured}
                onCheckedChange={(checked) => {
                  setSecured(checked);
                  if (!checked) {
                    setPassword("");
                  }
                  setValidationError(null);
                }}
              />
              <FieldContent>
                <FieldLabel htmlFor={`${formId}-secured`}>Network requires a password</FieldLabel>
                <FieldDescription>Uncheck for open networks without a WPA2 passphrase.</FieldDescription>
              </FieldContent>
            </Field>

            {secured ? (
              <Field data-invalid={validationError !== null || isRetryingFailedSsid || undefined}>
                <FieldLabel htmlFor={`${formId}-password`}>Password</FieldLabel>
                <ButtonGroup>
                  <Input
                    id={`${formId}-password`}
                    name="password"
                    type={showPassword ? "text" : "password"}
                    value={password}
                    onValueChange={(value) => {
                      setPassword(value);
                      setValidationError(null);
                    }}
                    autoComplete="off"
                    autoCapitalize="none"
                    autoCorrect="off"
                    spellCheck={false}
                    placeholder="Enter Wi-Fi password"
                  />
                  <Button
                    type="button"
                    variant="outline"
                    size="icon"
                    aria-label={showPassword ? "Hide password" : "Show password"}
                    onClick={() => setShowPassword((current) => !current)}
                  >
                    {showPassword ? <EyeOffIcon aria-hidden="true" /> : <EyeIcon aria-hidden="true" />}
                  </Button>
                </ButtonGroup>
                {isRetryingFailedSsid && status?.lastError ? (
                  <FieldError>Re-enter the password for {status.lastError.ssid}.</FieldError>
                ) : isKnownSelectedSsid ? (
                  <FieldDescription>Leave blank to keep the password already saved on the Kindle.</FieldDescription>
                ) : (
                  <FieldDescription>Enter the WPA2 password for this network.</FieldDescription>
                )}
              </Field>
            ) : null}

            {validationError ? <FieldError>{validationError}</FieldError> : null}

            {submitError ? (
              <Alert variant="destructive">
                <CircleAlertIcon aria-hidden="true" />
                <AlertTitle>
                  <strong>Could not connect</strong>
                </AlertTitle>
                <AlertDescription>
                  <Text size="xs" tone="muted">
                    {submitError}
                  </Text>
                </AlertDescription>
              </Alert>
            ) : null}
          </FieldGroup>
        </form>
      </CardContent>
      <CardFooter>
        <Stack direction="horizontal" gap="control" wrap>
          <Button type="submit" form={`${formId}-wifi`} loading={submitting} disabled={cancelling}>
            <WifiIcon aria-hidden="true" data-icon="inline-start" />
            Save and connect
          </Button>
          <Button
            type="button"
            variant="outline"
            loading={cancelling}
            disabled={submitting}
            onClick={() => {
              void handleCancel();
            }}
          >
            <XIcon aria-hidden="true" data-icon="inline-start" />
            Cancel
          </Button>
        </Stack>
      </CardFooter>
    </Card>
  );

  return (
    <Stack
      data-testid="WifiSetupApp"
      height="min-viewport"
      align="center"
      render={<main aria-label="Kindle Wi-Fi setup" />}
    >
      <Container width="sm" padding="panel">
        <Stack gap="section">
          {pageHeader}

          {status?.lastError ? (
            <Alert variant="destructive">
              <CircleAlertIcon aria-hidden="true" />
              <AlertTitle>
                <strong>Could not connect to {status.lastError.ssid}.</strong>
              </AlertTitle>
              <AlertDescription>
                <Text size="xs" tone="muted">
                  {status.lastError.message}
                </Text>
              </AlertDescription>
            </Alert>
          ) : null}

          {loadError ? (
            <ErrorAlert
              title="Could not load nearby networks"
              onRetry={() => {
                void handleReload();
              }}
            >
              {loadError}
            </ErrorAlert>
          ) : null}

          {!status && !loadError ? (
            <Card role="region" aria-label="Loading Wi-Fi scan">
              <CardContent>
                <Stack direction="horizontal" align="center" gap="control">
                  <Spinner aria-label="Loading" />
                  <Text tone="muted">Loading scanned Wi-Fi networks…</Text>
                </Stack>
              </CardContent>
            </Card>
          ) : null}

          {status?.lastError ? (
            <>
              {credentialsCard}
              {nearbyNetworksCard}
            </>
          ) : (
            <>
              {nearbyNetworksCard}
              {credentialsCard}
            </>
          )}

          {status && status.savedNetworks.length > 0 ? (
            <Card role="region" aria-label="Saved Wi-Fi networks" size="sm">
              <CardHeader>
                <CardTitle>
                  <h2>Saved on Kindle</h2>
                </CardTitle>
                <CardDescription>Previously configured networks stored on this device.</CardDescription>
              </CardHeader>
              <CardContent>
                <Stack direction="horizontal" gap="control" wrap>
                  {status.savedNetworks.map((name) => (
                    <Badge key={name} variant="outline">
                      {name}
                    </Badge>
                  ))}
                </Stack>
              </CardContent>
            </Card>
          ) : null}

          {status ? (
            <Stack direction="horizontal" align="center" justify="between" gap="control" wrap>
              <Text tone="muted" size="xs">
                Hotspot {status.hotspotSsid} closes automatically after {formatTimeoutMinutes(status.timeoutSecs)}.
              </Text>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => {
                  void handleReload();
                }}
              >
                <RotateCcwIcon aria-hidden="true" data-icon="inline-start" />
                Reload
              </Button>
            </Stack>
          ) : null}
        </Stack>
      </Container>
    </Stack>
  );
}
