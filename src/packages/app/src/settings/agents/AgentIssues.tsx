/* What needs the person, as cards at the top of the Agents page and of an
 * agent's own page. Each says what is wrong and what to do next, with the
 * buttons that do it: check again, set a path, open the agent. */
import { useState } from "react";
import type { NativeMethod } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { AgentLogo } from "../AgentLogo";
import { LinkButton, SmallButton } from "../SettingsControls";
import { Card, Pill, Row } from "../SettingsPrimitives";
import { CodeLine, Steps } from "../SettingsSteps";
import type { AgentItem, Issue } from "./agent-rows";
import { ClientPath, type SavePath } from "./ClientPath";
import { pathProblem, programName } from "./install-words";

export function AgentIssues({
  t,
  issues,
  items,
  action,
  pending,
  checking,
  recheck,
  save,
}: {
  t: Translate;
  issues: Issue[];
  items: AgentItem[];
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  pending: boolean;
  checking: boolean;
  recheck: () => void;
  save: SavePath;
}) {
  if (!issues.length) return null;
  return (
    <div className="agents-issues" data-guide="agents-issues">
      {issues.map((issue) => (
        <IssueCard
          key={`${issue.kind}:${issue.agent}:${"client" in issue ? issue.client.kind : ""}`}
          t={t}
          issue={issue}
          name={items.find((item) => item.id === issue.agent)?.name ?? ""}
          action={action}
          pending={pending}
          checking={checking}
          recheck={recheck}
          save={save}
        />
      ))}
    </div>
  );
}

function IssueCard({
  t,
  issue,
  name,
  action,
  pending,
  checking,
  recheck,
  save,
}: {
  t: Translate;
  issue: Issue;
  name: string;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  pending: boolean;
  checking: boolean;
  recheck: () => void;
  save: SavePath;
}) {
  const [copied, setCopied] = useState(false);
  const [path, setPath] = useState(false);
  const again = (
    <SmallButton variant="default" disabled={checking} onClick={recheck}>
      {t("Check again")}
    </SmallButton>
  );
  const logo = <AgentLogo source={issue.agent} size={18} />;
  if (issue.kind === "hooks")
    return (
      <Card>
        <Row
          icon={logo}
          title={t("{{agent}} has not allowed Agent HUD's hooks yet", {
            agent: name,
          })}
          subtitle={t(
            "Until then its requests do not show in the HUD or on your phone.",
          )}
          below={
            <Steps
              actions={
                <>
                  <SmallButton
                    variant="default"
                    disabled={pending}
                    onClick={() => void action("refresh")}
                  >
                    {t("Check again")}
                  </SmallButton>
                  <SmallButton
                    onClick={() =>
                      void action("open_client", { source: issue.agent })
                    }
                  >
                    {t("Open {{agent}}", { agent: name })}
                  </SmallButton>
                </>
              }
            >
              <p>
                {issue.text}{" "}
                {t("Waiting for review: {{hooks}}.", {
                  hooks: issue.hooks.join(", "),
                })}
              </p>
            </Steps>
          }
        >
          <Pill tone="orange">{t("Needs you")}</Pill>
        </Row>
      </Card>
    );
  if (issue.kind === "acp") {
    const [title, subtitle, state] = issueWords(t, issue, name);
    return (
      <Card>
        <Row
          icon={logo}
          title={title}
          subtitle={subtitle}
          below={
            <Steps actions={again}>
              <p>{issue.text}</p>
            </Steps>
          }
        >
          <Pill tone="orange">{state}</Pill>
        </Row>
      </Card>
    );
  }
  const client = issue.client;
  const program = programName(client);
  const [title, subtitle, state] = issueWords(t, issue, name);
  const command = client.command;
  return (
    <Card>
      <Row
        icon={logo}
        title={title}
        subtitle={subtitle}
        below={
          <>
            <Steps
              actions={
                <>
                  {again}
                  {issue.kind === "old" && client.pathSettable && (
                    <SmallButton onClick={() => setPath((value) => !value)}>
                      {t("Set path…")}
                    </SmallButton>
                  )}
                </>
              }
            >
              {(issue.kind === "missing" || issue.kind === "absent") &&
                client.installPage && (
                  <p>
                    {t(
                      "It is a separate program: installing the desktop app or the IDE does not install it.",
                    )}{" "}
                    <LinkButton href={client.installPage}>
                      {t("How to install {{program}}", { program })}
                    </LinkButton>
                  </p>
                )}
              {(issue.kind === "old" || issue.kind === "signedOut") &&
                command && (
                  <>
                    <p>
                      {issue.kind === "old"
                        ? t(
                            "Run it once in a terminal and let it update, then check again. Its quota and sessions stay readable meanwhile.",
                          )
                        : t(
                            "Run it in a terminal and sign in there, then check again.",
                          )}
                    </p>
                    <CodeLine
                      action={
                        <SmallButton
                          onClick={() =>
                            void navigator.clipboard
                              .writeText(command)
                              .then(() => setCopied(true))
                          }
                        >
                          {copied ? t("Copied") : t("Copy")}
                        </SmallButton>
                      }
                    >
                      {command}
                    </CodeLine>
                  </>
                )}
            </Steps>
            {(path || ["missing", "absent", "path"].includes(issue.kind)) && (
              <ClientPath
                t={t}
                said={issue.kind === "path"}
                client={client}
                pending={pending}
                save={save}
              />
            )}
          </>
        }
      >
        <Pill tone="orange">{state}</Pill>
      </Row>
    </Card>
  );
}

/** An issue in words: what is wrong, what follows from it, and the word or
 * two its pill says. The first is what an agent's row shows of it. */
export function issueWords(
  t: Translate,
  issue: Issue,
  name: string,
): [string, string, string] {
  if (issue.kind === "hooks")
    return [
      t("{{agent}} has not allowed Agent HUD's hooks yet", { agent: name }),
      t("Until then its requests do not show in the HUD or on your phone."),
      t("Needs you"),
    ];
  if (issue.kind === "acp")
    return [
      t("{{agent}} sessions cannot be driven now", { agent: name }),
      t(
        "A new session runs one turn in the background, and later messages cannot reach it.",
      ),
      t("Needs you"),
    ];
  const client = issue.client;
  const install = client.install;
  const program = programName(client);
  const values = { program, agent: name };
  return issue.kind === "missing"
    ? [
        t("{{program}} was not found", values),
        t(
          "{{agent}}'s route runs it, so new sessions and messages cannot go.",
          values,
        ),
        t("Not found"),
      ]
    : issue.kind === "absent"
      ? [
          t("{{program}} was not found", values),
          t("Install it, or set its path if it is somewhere else."),
          t("Not found"),
        ]
      : issue.kind === "signedOut"
        ? [
            t("{{program}} is not signed in", values),
            t(
              "Until it is, Agent HUD cannot read its quota or start it.",
              values,
            ),
            t("Not signed in"),
          ]
        : issue.kind === "old"
          ? [
              t("{{program}} needs an update", values),
              t(
                "{{version}} is installed. New sessions and messages need {{needs}} or later.",
                {
                  version: install?.version ?? t("An unknown version"),
                  needs: client.needsVersion ?? install?.needs ?? "",
                },
              ),
              t("Needs an update"),
            ]
          : [
              t("Check the path you set for {{program}}", values),
              (install && pathProblem(t, install, program)) ?? "",
              t("Check the path"),
            ];
}
