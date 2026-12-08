import XCTest

final class SignedSession: XCTestCase {
    func testAuthenticatedSession() throws {
        let app = XCUIApplication()
        app.launch()
        let read = app.buttons["Read topology record"]
        XCTAssertTrue(read.waitForExistence(timeout: 45))
        read.tap()
        XCTAssertTrue(app.staticTexts["Request failed"].waitForExistence(timeout: 45))
        let field = app.secureTextFields["Local access token"]
        XCTAssertTrue(field.exists)
        let file = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "session", withExtension: "txt"))
        let token = try String(contentsOf: file, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines)
        field.tap()
        field.typeText(token)
        read.tap()
        let answers = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "field-tech"))
        XCTAssertTrue(answers.firstMatch.waitForExistence(timeout: 150))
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

        app.terminate()
        app.launch()
        let restore = app.buttons["Restore previous execution"]
        XCTAssertTrue(restore.waitForExistence(timeout: 45))
        restore.tap()
        XCTAssertTrue(app.staticTexts["Request failed"].waitForExistence(timeout: 45))
        field.tap()
        field.typeText(token)
        restore.tap()
        XCTAssertTrue(answers.firstMatch.waitForExistence(timeout: 150))
        let restored = XCTAttachment(screenshot: app.screenshot())
        restored.name = "restored-ios"
        restored.lifetime = .keepAlways
        add(restored)
    }
}
