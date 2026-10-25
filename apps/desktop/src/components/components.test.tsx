import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import resolvedJson from "../fixtures/resolved.json";
import unresolvedJson from "../fixtures/unresolved.json";
import type { CalculationResult, Finding } from "../types";
import { Breakdown } from "./Breakdown";
import { FindingsPanel } from "./FindingsPanel";

const resolved = resolvedJson as CalculationResult;
const unresolved = unresolvedJson as CalculationResult;

describe("Breakdown", () => {
  it("shows the core's values for the resolved fixture", () => {
    render(<Breakdown result={resolved} />);
    expect(screen.getByTestId("required-length")).toHaveTextContent("25.900 m");
    expect(screen.getByTestId("selected-stock")).toHaveTextContent("30.000 m");
    expect(screen.queryByText("UNRESOLVED")).toBeNull();
  });

  it("lists contributions in core order", () => {
    render(<Breakdown result={resolved} />);
    const items = screen.getAllByRole("listitem").map((li) => li.textContent ?? "");
    expect(items.map((t) => t.split("synthetic")[0].split("Vertical")[0].split("Slack")[0])).toEqual([
      "segment S1",
      "segment S2",
      "",
      "",
    ]);
    expect(items[2]).toContain("Vertical rise");
    expect(items[3]).toContain("Slack");
  });

  it("shows UNRESOLVED with blocking findings, and no metre value for required length", () => {
    render(<Breakdown result={unresolved} />);
    const required = screen.getByTestId("required-length");
    expect(required).toHaveTextContent("UNRESOLVED");
    expect(required.textContent).not.toMatch(/\d/);
    expect(screen.getByTestId("measured-path")).toHaveTextContent("UNRESOLVED");
    expect(screen.getByTestId("selected-stock")).toHaveTextContent("UNRESOLVED");
    const alert = screen.getByRole("alert");
    expect(within(alert).getByText(/SEGMENT_UNRESOLVED/)).toBeInTheDocument();
    expect(within(alert).queryByText(/RULE_NOT_APPROVED/)).toBeNull();
  });
});

describe("FindingsPanel", () => {
  it("orders Error, Warning, Info, stable within a severity", () => {
    const mk = (severity: Finding["severity"], code: string): Finding => ({
      severity,
      code,
      subject: "x",
      message: "m",
    });
    render(
      <FindingsPanel
        findings={[
          mk("Info", "I1"),
          mk("Warning", "W1"),
          mk("Error", "E1"),
          mk("Warning", "W2"),
          mk("Error", "E2"),
          mk("Info", "I2"),
        ]}
      />,
    );
    const codes = screen.getAllByRole("listitem").map((li) => li.querySelector("code")?.textContent);
    expect(codes).toEqual(["E1", "E2", "W1", "W2", "I1", "I2"]);
  });
});
