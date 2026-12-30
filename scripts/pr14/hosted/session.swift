import XCTest

final class SignedSession: XCTestCase {
    private func authorize(_ app: XCUIApplication) throws {
        let field = app.secureTextFields["Local access token"]
        XCTAssertTrue(field.waitForExistence(timeout: 45))
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "session", withExtension: "txt"))
        let token = try String(contentsOf: file, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines)
        field.tap()
        field.typeText(token + "\n")
    }

    func testAuthenticatedSession() throws {
        let app = XCUIApplication()
        app.launch()
        let read = app.buttons["Read topology record"]
        XCTAssertTrue(read.waitForExistence(timeout: 45))
        read.tap()
        XCTAssertTrue(app.staticTexts["Request failed"].waitForExistence(timeout: 45))
        try authorize(app)
        read.tap()
        let answers = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "field-tech"))
        XCTAssertTrue(answers.firstMatch.waitForExistence(timeout: 150))
        // The fixture access token lives for 20 seconds. The assistant must renew
        // it without prompting the operator or repeating the workspace action.
        Thread.sleep(forTimeInterval: 21)
        app.buttons["Ask about this node"].tap()
        let assistantAnswer = app.staticTexts["fastgentic-assistant-answer"]
        let complete = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            assistantAnswer.exists && assistantAnswer.label.contains("field-tech") &&
                app.buttons["Ask about this node"].isHittable && !app.buttons["Working…"].exists &&
                !app.staticTexts["Request failed"].exists
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [complete], timeout: 150), .completed)
        XCTAssertFalse(app.staticTexts["Execution bookmark unavailable"].exists, "The simulator app could not persist its Keychain bookmark")
        XCUIDevice.shared.press(.home)
        app.activate()
        XCTAssertTrue(assistantAnswer.label.contains("field-tech"))
        let picture = XCTAttachment(screenshot: app.screenshot())
        picture.name = "authenticated-ios"
        picture.lifetime = .keepAlways
        add(picture)

        app.terminate()
    }

    func testRestoreAfterBackendRestart() throws {
        let app = XCUIApplication()
        app.launch()
        let restore = app.buttons["Restore previous execution"]
        XCTAssertTrue(restore.waitForExistence(timeout: 45))
        restore.tap()
        XCTAssertTrue(app.staticTexts["Request failed"].waitForExistence(timeout: 45))
        try authorize(app)
        restore.tap()
        let answer = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "field-tech")).firstMatch
        XCTAssertTrue(answer.waitForExistence(timeout: 150))
        let restored = XCTAttachment(screenshot: app.screenshot())
        restored.name = "restored-ios"
        restored.lifetime = .keepAlways
        add(restored)

        app.terminate()
    }

    func testSignedCatalogue() throws {
        let app = XCUIApplication()
        app.launch()
        let entry = app.buttons["Test signed handoff"]
        XCTAssertTrue(entry.waitForExistence(timeout: 45))
        entry.tap()
        let field = app.secureTextFields["Signed catalogue credential"]
        XCTAssertTrue(field.waitForExistence(timeout: 30))
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "catalogue", withExtension: "txt"))
        let token = try String(contentsOf: file, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines)
        field.tap()
        field.typeText(token + "\n")
        let open = app.buttons["Open signed handoff"]
        XCTAssertTrue(open.isEnabled)
        open.tap()
        XCTAssertTrue(app.staticTexts["Signed handoff opened"].waitForExistence(timeout: 150))
        let acknowledge = app.buttons["Acknowledge handoff"]
        for _ in 0..<5 where !acknowledge.isHittable { app.swipeUp() }
        XCTAssertTrue(acknowledge.waitForExistence(timeout: 30))
        acknowledge.tap()
        let redeemed = XCTNSPredicateExpectation(predicate: NSPredicate(format: "exists == false"), object: acknowledge)
        XCTAssertEqual(XCTWaiter.wait(for: [redeemed], timeout: 60), .completed)
        app.buttons["Resume signed handoff"].tap()
        XCTAssertTrue(app.staticTexts["Signed handoff completed"].waitForExistence(timeout: 60))
        XCTAssertTrue(app.staticTexts["approve"].waitForExistence(timeout: 60))
        let screenshot = XCTAttachment(screenshot: app.screenshot())
        screenshot.name = "signed-catalogue-ios"
        screenshot.lifetime = .keepAlways
        add(screenshot)
        app.terminate()
    }

    func testSharedCatalogue() throws {
        let app = XCUIApplication()
        app.launch()
        let catalogue = app.buttons["Test catalogue"]
        XCTAssertTrue(catalogue.waitForExistence(timeout: 45))
        catalogue.tap()
        XCTAssertTrue(app.staticTexts["Review details"].waitForExistence(timeout: 30))
        XCTAssertTrue(app.staticTexts["Synthetic fixture"].exists)
        XCTAssertFalse(app.buttons["Sign fixture"].exists)
        app.buttons["Confirm fixture"].tap()
        XCTAssertTrue(app.staticTexts["Fixture action received"].exists)
        app.buttons["Open secure workspace"].tap()
        XCTAssertTrue(app.staticTexts["Workspace fallback requested"].exists)
        let screenshot = XCTAttachment(screenshot: app.screenshot())
        screenshot.name = "catalogue-ios"
        screenshot.lifetime = .keepAlways
        add(screenshot)
        app.terminate()
    }

    func testDocumentPicker() throws {
        let app = XCUIApplication()
        app.launch()
        try authorize(app)
        let read = app.buttons["Read topology record"]
        let choose = app.buttons["Choose document photo"]
        func fail(_ phase: String, _ message: String) {
            let receipt = XCTAttachment(screenshot: app.screenshot())
            receipt.name = "picker-ios-\(phase)-failure"
            receipt.lifetime = .keepAlways
            self.add(receipt)
            XCTFail("Photo picker \(phase): \(message)")
        }
        guard read.waitForExistence(timeout: 30), read.isEnabled else {
            return fail("lookup", "Topology control unavailable")
        }
        read.tap()
        let lookup = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            choose.exists || app.staticTexts["Request failed"].exists
        }, object: nil)
        guard XCTWaiter.wait(for: [lookup], timeout: 150) == .completed, choose.exists else {
            return fail("lookup", app.staticTexts["Request failed"].exists
                ? "Topology request failed" : "No document action after topology lookup")
        }

        // During sheet animation XCTest can see Cancel with no usable activation
        // point. Resolve a unique button from two stable, on-screen snapshots.
        func cancelFrame(in root: XCUIElementSnapshot) -> CGRect? {
            var remaining = root.children
            var matches = [CGRect]()
            while let item = remaining.popLast() {
                if item.elementType == .button && (item.label == "Cancel" || item.identifier == "Cancel")
                    && item.isEnabled && item.frame.width >= 12 && item.frame.height >= 12
                    && root.frame.contains(item.frame) {
                    matches.append(item.frame)
                }
                remaining.append(contentsOf: item.children)
            }
            return matches.count == 1 ? matches[0] : nil
        }
        func openPicker(_ phase: String) -> CGRect? {
            choose.tap()
            let errors = ["Document preview unavailable", "Could not open photo", "Camera permission denied"]
            var previous: CGRect?
            var stable: CGRect?
            var problem: String?
            let ready = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
                problem = errors.first { app.staticTexts[$0].exists }
                if problem != nil { return true }
                guard let root = try? app.snapshot(), let frame = cancelFrame(in: root) else {
                    previous = nil
                    return false
                }
                if previous == frame { stable = frame }
                previous = frame
                return stable != nil
            }, object: nil)
            guard XCTWaiter.wait(for: [ready], timeout: 150) == .completed,
                  problem == nil, let frame = stable else {
                fail(phase, problem ?? "No stable Cancel button")
                return nil
            }
            return frame
        }
        guard let cancel = openPicker("initial") else { return }
        let bounds = app.frame
        app.coordinate(withNormalizedOffset: CGVector(dx: (cancel.midX - bounds.minX) / bounds.width,
                                                       dy: (cancel.midY - bounds.minY) / bounds.height)).tap()
        guard app.staticTexts["Selection cancelled"].waitForExistence(timeout: 30) else {
            return fail("cancel", "Missing cancellation confirmation")
        }
        let dismissed = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            !app.buttons["Cancel"].firstMatch.exists && choose.exists && choose.isEnabled
        }, object: nil)
        guard XCTWaiter.wait(for: [dismissed], timeout: 30) == .completed else {
            return fail("dismiss", "The first picker did not dismiss cleanly")
        }
        guard openPicker("reopen") != nil else { return }
        // The system sheet also contains an image in its privacy banner. Its
        // square photo tiles are separate accessibility elements in the grid.
        // The system picker updates its hierarchy as it loads thumbnails.
        // Read frames from one immutable snapshot, then tap the newest photo.
        var tile: CGRect?
        let gridReady = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            guard let root = try? app.snapshot() else { return false }
            var remaining = root.children
            var photos = [CGRect]()
            while let item = remaining.popLast() {
                let frame = item.frame
                if item.elementType == .image && frame.width >= root.frame.width / 5 &&
                    frame.width <= root.frame.width / 2 && abs(frame.width - frame.height) <= 4 &&
                    root.frame.contains(frame) {
                    photos.append(frame)
                }
                remaining.append(contentsOf: item.children)
            }
            tile = photos.min { a, b in
                a.minY == b.minY ? a.minX < b.minX : a.minY < b.minY
            }
            return tile != nil
        }, object: nil)
        guard XCTWaiter.wait(for: [gridReady], timeout: 30) == .completed, let photo = tile else {
            return fail("grid", "No visible photo tile")
        }
        let screen = app.frame
        app.coordinate(withNormalizedOffset: CGVector(dx: (photo.midX - screen.minX) / screen.width,
                                                       dy: (photo.midY - screen.minY) / screen.height)).tap()
        XCTAssertTrue(app.staticTexts["Document preview ready"].waitForExistence(timeout: 45))

        let receipt = XCTAttachment(screenshot: app.screenshot())
        receipt.name = "picker-ios"
        receipt.lifetime = .keepAlways
        add(receipt)
        let preview = app.descendants(matching: .any)["selected-document-preview"]
        XCTAssertTrue(preview.waitForExistence(timeout: 10))
        XCTAssertEqual(preview.label, "Selected document preview, 80 by 100 pixels")
    }

    func testOnboardingConsent() throws {
        let app = XCUIApplication()
        app.launch()
        try authorize(app)
        app.buttons["Onboarding desk"].tap()
        let record = app.buttons["Record consent"]
        XCTAssertTrue(record.waitForExistence(timeout: 30))
        record.tap()
        XCTAssertTrue(app.buttons["Consent received"].waitForExistence(timeout: 10))
        app.buttons["Record onboarding"].tap()
        let stage = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "awaiting_identity_check")).firstMatch
        let accepted = stage.waitForExistence(timeout: 190)
        let receipt = XCTAttachment(screenshot: app.screenshot())
        receipt.name = "onboarding-ios"
        receipt.lifetime = .keepAlways
        add(receipt)
        XCTAssertTrue(accepted, "Request failed visible: \(app.staticTexts["Request failed"].exists)")
    }
}
