import Foundation
import Vision

let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
try VNImageRequestHandler(url: URL(fileURLWithPath: CommandLine.arguments[1])).perform([request])
let text = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
print(text)
let labels = ["Ask about this node", "Read topology record"]
exit(labels.allSatisfy { text.localizedCaseInsensitiveContains($0) } ? 0 : 1)
