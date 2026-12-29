#pragma once
#include <cstdint>
namespace osc::next_mode {
// Host owns the visible display decision. Adapter's proven cooperative frame
// is necessary but not sufficient: the new surface must confirm visibility.
// This controller is not wired to production window visibility yet.
enum class Phase { Desktop, AwaitHookProof, AwaitHookVisible, Hook, AwaitDesktopReady, RecoverDesktop };
struct Ticket { std::uint64_t session=0,generation=0; };
struct Output { Phase phase=Phase::Desktop; bool requestDesktop=true,requestHook=false; bool desktopConfirmed=true,hookConfirmed=false; std::uint64_t transition=0; };
class Controller {
public:
    Output State() const noexcept{return out_;}
    bool RequestHook(Ticket t) noexcept{
        if(!t.session||!t.generation||out_.phase!=Phase::Desktop||!out_.desktopConfirmed)return false;
        target_=t;Advance();out_.phase=Phase::AwaitHookProof;out_.requestDesktop=true;out_.requestHook=false;out_.hookConfirmed=false;return true;
    }
    // Exact generation must have drawn a real frame in the authorized owned target.
    bool HookProof(Ticket t,std::uint64_t sequence,bool rendered) noexcept{
        if(out_.phase!=Phase::AwaitHookProof||!Matches(t)||!sequence||!rendered)return false;
        proof_=sequence;out_.requestHook=true;out_.phase=Phase::AwaitHookVisible;return true;
    }
    // The consumer confirms the exact published frame and visible target.
    // Only then may Desktop be hidden. Until then the old surface stays.
    bool HookVisible(Ticket t,std::uint64_t sequence,bool visible) noexcept{
        if(out_.phase!=Phase::AwaitHookVisible||!Matches(t)||!visible||sequence!=proof_)return false;
        out_.hookConfirmed=true;out_.requestDesktop=false;out_.desktopConfirmed=false;out_.phase=Phase::Hook;return true;
    }
    bool RequestDesktop() noexcept{
        if(out_.phase==Phase::Desktop)return false;
        Advance();out_.requestDesktop=true;
        if(out_.phase==Phase::Hook||out_.phase==Phase::AwaitDesktopReady){
            out_.phase=Phase::AwaitDesktopReady;out_.requestHook=out_.hookConfirmed;
        }else{
            // Desktop was never hidden during an incomplete transition.
            out_.requestHook=false;out_.hookConfirmed=false;
            if(out_.desktopConfirmed){out_.phase=Phase::Desktop;Clear();}
            else out_.phase=Phase::RecoverDesktop;
        }
        return true;
    }
    bool DesktopPresented(std::uint64_t transition,bool visible) noexcept{
        if(transition!=out_.transition||!visible||
          (out_.phase!=Phase::AwaitDesktopReady&&out_.phase!=Phase::RecoverDesktop))return false;
        out_.desktopConfirmed=true;out_.requestDesktop=true;out_.requestHook=false;out_.hookConfirmed=false;out_.phase=Phase::Desktop;Clear();return true;
    }
    // A broken surface cannot remain confirmed. Request the Desktop
    // immediately and report a recovering state rather than pretending that
    // UI is visible. Actual renderer/widget acknowledgment is still needed.
    bool HookLost(Ticket t) noexcept{
        if(!Matches(t)||out_.phase==Phase::Desktop)return false;
        Advance();out_.requestDesktop=true;out_.requestHook=false;out_.hookConfirmed=false;
        if(out_.desktopConfirmed){out_.phase=Phase::Desktop;Clear();}
        else out_.phase=Phase::RecoverDesktop;
        return true;
    }
    bool Timeout(std::uint64_t transition) noexcept{
        if(transition!=out_.transition||!target_.session||out_.phase==Phase::Desktop||out_.phase==Phase::Hook)return false;
        return HookLost(target_);
    }
private:
    Output out_{};Ticket target_{};std::uint64_t proof_=0;
    bool Matches(Ticket t)const noexcept{return t.session&&t.session==target_.session&&t.generation==target_.generation;}
    void Advance()noexcept{++out_.transition;if(!out_.transition)++out_.transition;}
    void Clear()noexcept{target_={};proof_=0;}
};
}
