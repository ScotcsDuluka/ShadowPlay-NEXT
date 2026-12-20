#pragma once
#include <windows.h>
#include <cstring>
#include <string>

namespace overlay_control {
inline bool Transfer(HANDLE h, HANDLE event, void* data, DWORD len, bool write,
                     DWORD& count) {
  OVERLAPPED io{}; io.hEvent = event; count = 0;
  if (!ResetEvent(event)) return false;
  if (write ? WriteFile(h, data, len, &count, &io)
            : ReadFile(h, data, len, &count, &io)) return true;
  if (GetLastError() != ERROR_IO_PENDING) return false;
  if (WaitForSingleObject(event, 350) != WAIT_OBJECT_0) {
    CancelIoEx(h, &io);
    GetOverlappedResult(h, &io, &count, TRUE);
    return false;
  }
  return GetOverlappedResult(h, &io, &count, FALSE) != FALSE;
}
inline bool Send(const char* action,
                 const wchar_t* pipe = LR"(\\.\pipe\Duluka.ShadowPlay.Next.Control.v1)") {
  if (std::strcmp(action, "overlay.open") && std::strcmp(action, "overlay.close"))
    return false;
  HANDLE h = CreateFileW(pipe, FILE_READ_DATA | FILE_WRITE_DATA | SYNCHRONIZE,
                         0, nullptr, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, nullptr);
  if (h == INVALID_HANDLE_VALUE) return false;
  HANDLE event = CreateEventW(nullptr, TRUE, FALSE, nullptr);
  if (!event) { CloseHandle(h); return false; }
  std::string req = std::string("{\"v\":1,\"command\":\"") + action + "\"}";
  const std::string ack = std::string("{\"v\":1,\"ok\":true,\"result\":\"received\",\"mode\":") +
    (std::strcmp(action, "overlay.open") == 0 ? "true}\n" : "false}\n");
  char response[128]{};
  DWORD n = 0;
  bool ok = Transfer(h, event, &req[0], static_cast<DWORD>(req.size()), true, n) &&
    n == req.size() && Transfer(h, event, response, sizeof(response), false, n) &&
    n == ack.size() && std::memcmp(response, ack.data(), n) == 0;
  CloseHandle(event);
  CloseHandle(h);
  return ok;
}
}
