# P6 — CEF73 message-router callback posting gate (task 000025) — CONDITIONAL, UNAPPLIED

## Status
- NO contract gap is provable on MateBook: the CEF73 headers are not on this machine and no
  native compile exists. Everything below is either source-proven (launcher_query_handler.cpp)
  or labeled RECALL (training memory of CEF docs) — RECALL is NOT evidence.
- Source-proven today (pinned by tests/launcher-callback-threading-contract.test.cjs):
  * OPEN_OVERLAY completes its router Callback on the detached worker thread
    (launcher_query_handler.cpp, LAUNCHER_OPEN_OVERLAY block: RespondOk inside the detached
    std::thread).
  * EXIT_ALL completes its router Callback on the query thread (RespondOk BEFORE the worker
    starts); only the app's own window-close callback is posted via
    CefPostTask(TID_UI, QueryHandlerUiTask) — because that callback touches browser/window
    state, which is genuinely UI-affine.
  * Both patterns coexist in one file; no UI-thread posting wrapper for router Callbacks exists.
- Page-half safety is PROVEN regardless of the native threading model: late onSuccess after
  timeout+cancel, late onFailure after success, and callback-after-close are all inert
  (settled guard) — see the harness tests in the same file.

## AORUS header gate (exact commands; run BEFORE any P6 decision)
1. Locate the CEF73 SDK header:
   Get-ChildItem "$env:CEF_ROOT","C:\My Project\cef-sdk" -Recurse -Filter cef_message_router.h -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName
   (build-dev.ps1 requires CEF_ROOT; D:\cef73-build does not exist on MateBook and must be
   checked on AORUS separately.)
2. Read the Callback contract:
   Select-String -Path <found-header> -Pattern "class Callback" -Context 0,30
   Select-String -Path <dir>\cef_browser.h -Pattern "SendProcessMessage" -Context 2,8
3. Decision matrix:
   * Header allows any browser-process thread -> record verdict NO-GAP with the quoted lines;
     close the Done\000007 VERIFY item; do NOT apply P6.
   * Header requires the UI thread -> apply the conditional P6 sketch below, compile, re-run
     suites, then bounded live smoke.
4. STOP-ON-MISMATCH: AORUS launcher sources may not carry the MateBook uncommitted fixes
   (tasks 000004+). Verify content before treating any test pin as applicable there.

## Conditional P6 sketch (apply ONLY under the UI-thread-only verdict)
    // launcher_query_handler.cpp — beside QueryHandlerUiTask
    class QueryResponseTask : public CefTask {
     public:
      QueryResponseTask(CefRefPtr<Callback> cb, std::string response, bool ok, int code)
          : cb_(cb), response_(std::move(response)), ok_(ok), code_(code) {}
      void Execute() override {
        if (ok_) cb_->Success(response_); else cb_->Failure(code_, response_);
      }
     private:
      CefRefPtr<Callback> cb_; std::string response_; bool ok_; int code_;
      IMPLEMENT_REFCOUNTING(QueryResponseTask);
    };
    static void RespondOk(CefRefPtr<CefMessageRouterBrowserSide::Callback> cb,
                          const std::string& response) {
      CefPostTask(TID_UI, new QueryResponseTask(cb, response, true, 0));
    }
    static void RespondFail(CefRefPtr<CefMessageRouterBrowserSide::Callback> cb,
                            int code, const std::string& msg) {
      CefPostTask(TID_UI, new QueryResponseTask(cb, msg, false, code));
    }
Effects if applied: every router Callback completes exactly once on the UI thread regardless of
the dispatching thread; safe under BOTH threading models (serializing on the UI thread is never
wrong), at the cost of one task hop per reply. Callback-after-close remains bounded by the
router's browser lifetime handling (verify against the same header) and by the page-side
settled guard proven above.
RECALL NOTE (not evidence): CEF message-router documentation in recent CEF versions states the
browser-side Callback may be invoked from any browser-process thread; if the CEF73 header says
the same, P6 is unnecessary. Verify first.
