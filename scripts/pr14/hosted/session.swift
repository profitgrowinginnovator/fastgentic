import XCTest

final class SignedSession: XCTestCase {
    private func authorize(_ app: XCUIApplication) throws {
        let field = app.secureTextFields["Local access token"]
        XCTAssertTrue(field.exists)
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "session", withExtension: "txt"))
        let token = try String(contentsOf: file, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines)
        field.tap()
        field.typeText(token)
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
        let complete = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in answers.count == 2 }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [complete], timeout: 150), .completed)
        XCUIDevice.shared.press(.home)
        app.activate()
        XCTAssertEqual(answers.count, 2)
        let picture = XCTAttachment(screenshot: app.screenshot())
        picture.name = "authenticated-ios"
        picture.lifetime = .keepAlways
        add(picture)

        app.buttons["Onboarding desk"].tap()
        app.buttons["Record consent"].tap()
        app.buttons["Record onboarding"].tap()
        let consent = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "awaiting_identity_check")).firstMatch
        XCTAssertTrue(consent.waitForExistence(timeout: 150))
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

        let choose = app.buttons["Choose document photo"]
        XCTAssertTrue(choose.exists)
        choose.tap()
        let cancel = app.buttons["Cancel"].firstMatch
        XCTAssertTrue(cancel.waitForExistence(timeout: 30))
        cancel.tap()
        XCTAssertTrue(app.staticTexts["Selection cancelled"].waitForExistence(timeout: 30))
        choose.tap()
        let image = app.scrollViews.images.firstMatch
        XCTAssertTrue(image.waitForExistence(timeout: 30))
        image.tap()
        XCTAssertTrue(app.staticTexts["Document preview ready"].waitForExistence(timeout: 45))

    }
}
