import Foundation
import StoreKit

public typealias NshPurchasesReply = @convention(c) (UInt64, UnsafePointer<CChar>) -> Void

private struct Refusal: Error {
    let code: Int
    let message: String

    static let cancelled = Refusal(code: 2, message: "cancelled")
    static let unverified = Refusal(code: 3, message: "the transaction failed verification")
    static let notAllowed = Refusal(code: 4, message: "payments are not allowed")
    static let noProduct = Refusal(code: 5, message: "no such product")
    static let noStorefront = Refusal(code: 0, message: "no storefront")
    static let notFound = Refusal(code: -1, message: "no unfinished transaction has that id")
    static let invalid = Refusal(code: -2, message: "the request is not valid")
}

private let updates = Task.detached {
    for await update in Transaction.updates {
        if case .verified(let transaction) = update, transaction.revocationDate != nil {
            await transaction.finish()
        }
    }
}

@_cdecl("nsh_purchases_call")
public func nshPurchasesCall(
    _ id: UInt64,
    _ operation: UnsafePointer<CChar>,
    _ arguments: UnsafePointer<CChar>,
    _ reply: NshPurchasesReply
) {
    _ = updates
    let operation = String(cString: operation)
    let data = Data(String(cString: arguments).utf8)
    let arguments = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
    if operation == "purchase" {
        Task { @MainActor in
            await respond(id, reply) { try await purchase(arguments) }
        }
    } else {
        Task {
            await respond(id, reply) { try await perform(operation, arguments) }
        }
    }
}

private func respond(_ id: UInt64, _ reply: NshPurchasesReply, _ work: () async throws -> Any) async {
    let answer: [String: Any]
    do {
        answer = ["ok": try await work()]
    } catch {
        let refusal = refusal(for: error)
        answer = ["code": refusal.code, "message": refusal.message]
    }
    guard let data = try? JSONSerialization.data(withJSONObject: answer) else {
        "{}".withCString { reply(id, $0) }
        return
    }
    String(decoding: data, as: UTF8.self).withCString { reply(id, $0) }
}

private func refusal(for error: Error) -> Refusal {
    if let refusal = error as? Refusal { return refusal }
    let message = error.localizedDescription
    if let error = error as? StoreKitError {
        switch error {
        case .userCancelled: return .cancelled
        case .networkError: return Refusal(code: 7, message: message)
        case .notAvailableInStorefront: return .noProduct
        default: return Refusal(code: 0, message: message)
        }
    }
    if let error = error as? Product.PurchaseError {
        switch error {
        case .purchaseNotAllowed: return .notAllowed
        case .productUnavailable: return .noProduct
        default: return Refusal(code: -2, message: message)
        }
    }
    if error is URLError { return Refusal(code: 7, message: message) }
    return Refusal(code: 0, message: message)
}

private func perform(_ operation: String, _ arguments: [String: Any]) async throws -> Any {
    switch operation {
    case "products":
        let ids = arguments["ids"] as? [String] ?? []
        return try await Product.products(for: ids).map(describe)
    case "finish":
        try await finish(arguments["id"] as? String ?? "")
        return NSNull()
    case "restore":
        try await AppStore.sync()
        return await restored()
    case "unfinished":
        return await unfinished()
    case "entitlements":
        return await entitlements()
    case "storefront":
        guard let storefront = await Storefront.current else { throw Refusal.noStorefront }
        return storefront.countryCode
    default:
        throw Refusal.invalid
    }
}

private func describe(_ product: Product) -> [String: Any] {
    let kind: Int
    if product.type == .consumable {
        kind = 0
    } else if product.type == .nonConsumable {
        kind = 1
    } else {
        kind = 2
    }
    return [
        "id": product.id,
        "title": product.displayName,
        "description": product.description,
        "price": product.displayPrice,
        "currency": product.priceFormatStyle.currencyCode,
        "kind": kind,
    ]
}

private func describe(_ transaction: Transaction, receipt: String, state: Int) -> [String: Any] {
    [
        "id": String(transaction.id),
        "productId": transaction.productID,
        "state": state,
        "receipt": receipt,
        "purchasedAtMs": milliseconds(transaction.purchaseDate),
    ]
}

private func milliseconds(_ date: Date) -> UInt64 {
    UInt64(max(0, date.timeIntervalSince1970 * 1000))
}

@MainActor
private func purchase(_ arguments: [String: Any]) async throws -> Any {
    let id = arguments["productId"] as? String ?? ""
    let quantity = arguments["quantity"] as? Int ?? 1
    var options: Set<Product.PurchaseOption> = []
    if quantity > 1 {
        options.insert(.quantity(quantity))
    }
    if let account = arguments["account"] as? String {
        guard let token = UUID(uuidString: account) else { throw Refusal.invalid }
        options.insert(.appAccountToken(token))
    }
    guard AppStore.canMakePayments else { throw Refusal.notAllowed }
    guard let product = try await Product.products(for: [id]).first else { throw Refusal.noProduct }
    switch try await product.purchase(options: options) {
    case .success(let result):
        guard case .verified(let transaction) = result else { throw Refusal.unverified }
        return describe(transaction, receipt: result.jwsRepresentation, state: 1)
    case .userCancelled:
        throw Refusal.cancelled
    case .pending:
        return ["id": "pending:\(id)", "productId": id, "state": 0, "receipt": ""]
    @unknown default:
        throw Refusal(code: 0, message: "unknown purchase result")
    }
}

private func unfinished() async -> [[String: Any]] {
    var waiting: [[String: Any]] = []
    for await result in Transaction.unfinished {
        guard case .verified(let transaction) = result else { continue }
        if transaction.revocationDate != nil {
            await transaction.finish()
            continue
        }
        waiting.append(describe(transaction, receipt: result.jwsRepresentation, state: 1))
    }
    return waiting
}

private func finish(_ id: String) async throws {
    for await result in Transaction.unfinished {
        if case .verified(let transaction) = result, String(transaction.id) == id {
            await transaction.finish()
            return
        }
    }
    throw Refusal.notFound
}

private func restored() async -> [[String: Any]] {
    var owned: [[String: Any]] = []
    for await result in Transaction.currentEntitlements {
        guard case .verified(let transaction) = result else { continue }
        owned.append(describe(transaction, receipt: result.jwsRepresentation, state: 2))
    }
    return owned
}

private func entitlements() async -> [[String: Any]] {
    var held: [[String: Any]] = []
    for await result in Transaction.currentEntitlements {
        guard case .verified(let transaction) = result, !transaction.isUpgraded else { continue }
        var entry: [String: Any] = ["productId": transaction.productID]
        if let expires = transaction.expirationDate {
            entry["expiresAtMs"] = milliseconds(expires)
        }
        held.append(entry)
    }
    return held
}
