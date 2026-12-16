import { createContext, useContext } from "react";
import { Button, Text, View } from "react-native";
import { JSONUIProvider, Renderer, type ComponentRenderProps } from "@json-render/react-native";
import { presentationActionSchema, type ActionButtonProps, updateSignedPresentation, sourcedPresentationKinds, type ChartProps, type FeedbackProps, type MetricProps } from "@fastgentic/react/presentation-contract";

const sourcedFallbacks = Object.fromEntries(sourcedPresentationKinds.map(kind => [kind,
  ({ element: { props } }: ComponentRenderProps<{ title: string }>) => (
    <View><Text accessibilityRole="header">{props.title}</Text><Text>Open the web workspace to view details.</Text></View>
  ),
]));

type NativeActionControls = {
  labels: ReadonlyMap<string, string>;
  disabled: (id: string) => boolean;
  press: (id: string) => void;
};
const NativeActions = createContext<NativeActionControls | null>(null);

const registry = {
  ...sourcedFallbacks,
  PagedTable: () => <Text>Open the web workspace to view record pages.</Text>,
  ConversationTable: () => <Text>Open the web workspace to view conversation history.</Text>,
  Accordion: ({ element, children }: ComponentRenderProps<{ title: string }>) => (
    <View><Text accessibilityRole="header">{element.props.title}</Text>{children}</View>
  ),
  ActionButton: ({ element }: ComponentRenderProps<ActionButtonProps>) => {
    const controls = useContext(NativeActions);
    const { actionId } = element.props;
    const label = controls?.labels.get(actionId);
    return controls && label ? (
      <Button title={label} disabled={controls.disabled(actionId)} onPress={() => controls.press(actionId)} />
    ) : null;
  },
  BarChart: ({ element: { props } }: ComponentRenderProps<ChartProps>) => (
    <View>
      <Text accessibilityRole="header">{props.title}</Text>
      {props.series.map(({ label, value }, index) => (
        <Text key={index}>{label} {value} {props.unit}</Text>
      ))}
    </View>
  ),
  KPI: ({ element: { props } }: ComponentRenderProps<MetricProps>) => (
    <View><Text>{props.label}</Text><Text>{props.value}</Text>{props.detail && <Text>{props.detail}</Text>}</View>
  ),
  PresentationState: ({ element: { props } }: ComponentRenderProps<FeedbackProps>) => (
    <View accessibilityLiveRegion="polite">
      <Text accessibilityRole={props.kind === "error" ? "alert" : undefined}>{props.title}</Text>
      {props.detail && <Text>{props.detail}</Text>}
    </View>
  ),
  Answer: ({ element, children }: ComponentRenderProps<{ text: string }>) => (
    <View><Text accessibilityLiveRegion="polite">{element.props.text}</Text>{children}</View>
  ),
  Stack: ({ children }: ComponentRenderProps) => <View>{children}</View>,
  Grid: ({ children }: ComponentRenderProps) => <View>{children}</View>,
  Card: ({ element, children }: ComponentRenderProps<{ title?: string; description?: string }>) => (
    <View>
      {element.props.title && <Text accessibilityRole="header">{element.props.title}</Text>}
      {element.props.description && <Text>{element.props.description}</Text>}
      {children}
    </View>
  ),
  Heading: ({ element }: ComponentRenderProps<{ text: string }>) => (
    <Text accessibilityRole="header">{element.props.text}</Text>
  ),
  StatusBadge: ({ element }: ComponentRenderProps<{ label: string }>) => <Text>{element.props.label}</Text>,
  RecordDetail: ({ element, children }: ComponentRenderProps<{ title: string; rows: { label: string; value: string }[] }>) => (
    <View>
      <Text accessibilityRole="header">{element.props.title}</Text>
      {element.props.rows.map((row, index) => (
        <View key={index}><Text>{row.label}</Text><Text>{row.value}</Text></View>
      ))}
      {children}
    </View>
  ),
  RecordTable: ({ element }: ComponentRenderProps<{ title: string; headers: string[]; rows: { id: string; cells: string[] }[] }>) => (
    <View>
      <Text accessibilityRole="header">{element.props.title}</Text>
      {element.props.rows.map((row) => (
        <View key={row.id}>
          {row.cells.map((value, column) => (
            <Text key={column}>{element.props.headers[column]} {value}</Text>
          ))}
        </View>
      ))}
    </View>
  ),
};

export function FastgenticSignedPresentation({
  spec,
  patches,
  actions,
  onOpenWorkspace,
  onAction,
  actionDisabled = false,
  submittedReferences,
}: {
  spec: unknown;
  patches?: unknown;
  actions?: readonly unknown[];
  onOpenWorkspace?: () => void;
  onAction?: (reference: string) => void;
  actionDisabled?: boolean;
  submittedReferences?: ReadonlySet<string>;
}) {
  const view = updateSignedPresentation(spec, patches);
  const openWorkspace = onOpenWorkspace && (
    <Button title="Open secure workspace" onPress={onOpenWorkspace} />
  );
  if (!view) {
    return (
      <View>
        <Text accessibilityRole="alert">Unsupported presentation.</Text>
        {openWorkspace}
      </View>
    );
  }
  const elements = Object.values(view.elements);
  const offered = presentationActionSchema.safeParse(actions ?? []);
  const offers = offered.success ? offered.data : [];
  const labels = new Map<string, string>();
  const references = new Map<string, string>();
  const placed = new Set(elements.filter(({ type, props }) =>
    type === "ActionButton" && !props.confirmation && !props.disclosure,
  ).map(({ props }) => props.actionId));
  if (
    onAction && new Set(offers.map(({ id }) => id)).size === offers.length &&
    new Set(offers.map(({ reference }) => reference)).size === offers.length
  ) {
    for (const offer of offers) {
      if (!placed.has(offer.id) || offer.text_input || offer.sandbox_document) continue;
      labels.set(offer.id, offer.label);
      references.set(offer.id, offer.reference);
    }
  }
  const remainingActions = (actions?.length ?? 0) > labels.size;
  const needsWorkspace = remainingActions || elements.some(({ type }) =>
    sourcedPresentationKinds.some((kind) => kind === type) ||
    type === "PagedTable" || type === "ConversationTable",
  );
  return (
    <JSONUIProvider registry={registry}>
      <NativeActions.Provider value={{
        labels,
        disabled(id) {
          const reference = references.get(id);
          return actionDisabled || Boolean(reference && submittedReferences?.has(reference));
        },
        press(id) {
          const reference = references.get(id);
          if (reference && !actionDisabled && !submittedReferences?.has(reference)) {
            onAction?.(reference);
          }
        },
      }}>
        <Renderer spec={view} registry={registry} includeStandard={false} />
      </NativeActions.Provider>
      {remainingActions && <Text>Open this execution on the web to take action.</Text>}
      {needsWorkspace && openWorkspace}
    </JSONUIProvider>
  );
}
