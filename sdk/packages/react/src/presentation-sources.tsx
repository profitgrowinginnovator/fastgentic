import { createContext, useContext } from "react";
import type { ComponentRenderProps } from "@json-render/react";
import {
  FastgenticDocumentComparison, FastgenticDocumentVersionHistory, FastgenticDocumentViewer,
} from "./documents.js";
import { FastgenticRiskAssessment } from "./evidence.js";
import {
  FastgenticArtifactInspector, FastgenticExecutionGraph, FastgenticMetricsSummary,
  FastgenticProtocolInspector, FastgenticTraceTimeline,
} from "./explorer.js";
import { sourcedPresentationKinds, type SourcedPresentationKind } from "./presentation-contract.js";
import { FastgenticProcessTimeline } from "./timeline.js";

type SourceData = {
  DocumentViewer: {
    text: unknown;
    pages?: readonly string[];
    downloads?: readonly { label: string; run: () => Promise<void> }[];
  };
  DocumentComparison: { edits: unknown };
  DocumentVersionHistory: { original: string; reviewed: string };
  ProcessTimeline: {
    milestones: readonly { id: string; label: string }[];
    exceptions: readonly { id: string; label: string }[];
    current: string;
  };
  RiskAssessment: { record: unknown };
  ExecutionGraph: { value: unknown };
  TraceTimeline: { value: unknown };
  ArtifactInspector: { value: unknown };
  ProtocolInspector: { value: unknown };
  MetricsSummary: { value: unknown };
};

export type PresentationSource = {
  [Kind in SourcedPresentationKind]: { kind: Kind; data: SourceData[Kind] }
}[SourcedPresentationKind];

// The embedding supplies only sources authorized for this view and principal.
// Replace the map on view, execution or session changes. A signed spec selects
// a supplied slot without opening or fetching resources.
export const PresentationSourcesContext = createContext<ReadonlyMap<string, PresentationSource> | undefined>(undefined);

type SourceProps = { title: string; source: string };

function SourcedPresentation({ element }: ComponentRenderProps<SourceProps>) {
  const { title, source } = element.props;
  const binding = useContext(PresentationSourcesContext)?.get(source);
  if (!binding || binding.kind !== element.type) return <p role="status">{title} unavailable.</p>;
  const component = binding.kind + "@1";
  const spec = { component, title };

  switch (binding.kind) {
    case "DocumentViewer":
      return <FastgenticDocumentViewer spec={spec} text={binding.data.text} pages={binding.data.pages} downloads={binding.data.downloads} />;
    case "DocumentComparison":
      return <FastgenticDocumentComparison spec={spec} edits={binding.data.edits} />;
    case "DocumentVersionHistory":
      return <FastgenticDocumentVersionHistory
        spec={{ ...spec, originalLabel: "Original revision", reviewedLabel: "Reviewed revision" }}
        original={binding.data.original} reviewed={binding.data.reviewed} />;
    case "ProcessTimeline":
      return <FastgenticProcessTimeline
        spec={{ ...spec, field: "current", milestones: binding.data.milestones, exceptions: binding.data.exceptions }}
        record={{ current: binding.data.current }} />;
    case "RiskAssessment":
      return <FastgenticRiskAssessment spec={{ ...spec, findingLabel: "Finding", decisionLabel: "Decision",
        documentLabel: "Document digest", executionLabel: "Execution" }} record={binding.data.record} />;
    case "ExecutionGraph":
      return <FastgenticExecutionGraph spec={spec} value={binding.data.value} />;
    case "TraceTimeline":
      return <FastgenticTraceTimeline spec={spec} value={binding.data.value} />;
    case "ArtifactInspector":
      return <FastgenticArtifactInspector spec={spec} value={binding.data.value} />;
    case "ProtocolInspector":
      return <FastgenticProtocolInspector spec={spec} value={binding.data.value} />;
    case "MetricsSummary":
      return <FastgenticMetricsSummary spec={spec} value={binding.data.value} />;
  }
}

export const sourcedRegistry = Object.fromEntries(
  sourcedPresentationKinds.map(kind => [kind, (props: ComponentRenderProps<SourceProps>) => (
    <div className="fg-resource" data-kind={kind}><SourcedPresentation {...props} /></div>
  )]),
);
