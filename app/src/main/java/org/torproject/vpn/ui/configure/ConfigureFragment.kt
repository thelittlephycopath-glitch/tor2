package org.torproject.vpn.ui.configure

import android.app.AlertDialog
import android.content.Intent
import android.net.VpnService
import android.os.Bundle
import android.provider.Settings
import android.util.Log
import android.view.View
import android.widget.Toast
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import androidx.fragment.app.viewModels
import androidx.navigation.fragment.findNavController
import org.torproject.vpn.MainActivityViewModel
import org.torproject.vpn.R
import org.torproject.vpn.autonomy.AndroidLeakVerificationProbe
import org.torproject.vpn.autonomy.LeakVerificationGate
import org.torproject.vpn.databinding.FragmentConfigureBinding
import org.torproject.vpn.extensions.navigateTo
import org.torproject.vpn.features.PanicAction
import org.torproject.vpn.features.PanicPlan
import org.torproject.vpn.ui.base.view.BaseDialogFragment
import org.torproject.vpn.ui.configure.model.ConfigureFragmentViewModel
import org.torproject.vpn.ui.navigation.Destination
import org.torproject.vpn.utils.navigateSafe
import org.torproject.vpn.utils.setStatusBarColor
import org.torproject.vpn.vpn.OverlayLabVpnService
import org.torproject.vpn.vpn.VpnStatusObservable

class ConfigureFragment : Fragment(R.layout.fragment_configure), ClickHandler {
    companion object {
        val TAG: String = ConfigureFragment::class.java.simpleName
    }

    private val activityViewModel: MainActivityViewModel by activityViewModels()
    private val configureFragmentViewModel: ConfigureFragmentViewModel by viewModels()

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        val binding = FragmentConfigureBinding.bind(view)
        binding.viewModel = configureFragmentViewModel
        binding.handler = this
        binding.lifecycleOwner = viewLifecycleOwner

        setStatusBarColor(binding.appBar)

        binding.quickstart.isChecked = configureFragmentViewModel.startOnBoot.value
        binding.quickstart.setOnCheckedChangeListener(
            configureFragmentViewModel::onStartOnBootChanged
        )
        binding.automaticRecovery.isChecked = configureFragmentViewModel.automaticRecovery.value
        binding.automaticRecovery.setOnCheckedChangeListener(
            configureFragmentViewModel::onAutomaticRecoveryChanged
        )
        binding.automaticBridgeFailover.isChecked =
            configureFragmentViewModel.automaticBridgeFailover.value
        binding.automaticBridgeFailover.setOnCheckedChangeListener(
            configureFragmentViewModel::onAutomaticBridgeFailoverChanged
        )
        binding.isolatePerApp.isChecked = configureFragmentViewModel.isolatePerApp.value
        binding.isolatePerApp.setOnCheckedChangeListener(
            configureFragmentViewModel::onIsolatePerAppChanged
        )
        binding.isolatePerRequest.isChecked = configureFragmentViewModel.isolatePerRequest.value
        binding.isolatePerRequest.setOnCheckedChangeListener(
            configureFragmentViewModel::onIsolatePerRequestChanged
        )
        binding.preferStealthTransports.isChecked =
            configureFragmentViewModel.preferStealthTransports.value
        binding.preferStealthTransports.setOnCheckedChangeListener(
            configureFragmentViewModel::onPreferStealthTransportsChanged
        )
        binding.pauseRecoveryOnBatterySaver.isChecked =
            configureFragmentViewModel.pauseRecoveryOnBatterySaver.value
        binding.pauseRecoveryOnBatterySaver.setOnCheckedChangeListener(
            configureFragmentViewModel::onPauseRecoveryOnBatterySaverChanged
        )
        binding.clearLogOnVpnStop.isChecked =
            configureFragmentViewModel.clearLogOnVpnStop.value
        binding.clearLogOnVpnStop.setOnCheckedChangeListener(
            configureFragmentViewModel::onClearLogOnVpnStopChanged
        )
        binding.verboseLogs.isChecked = configureFragmentViewModel.verboseLogs.value
        setCheckedChangeListener(binding)

        binding.exitLocation.subtitle = configureFragmentViewModel.exitNodeCountry
        binding.bridges.subtitle = configureFragmentViewModel.selectedBridgeType
        activityViewModel.bottomNavBarHeight.observe(viewLifecycleOwner) { height ->
            binding.spacer.post {
                val params = binding.spacer.layoutParams
                params.height = height
                binding.spacer.layoutParams = params
            }
        }

        ViewCompat.setOnApplyWindowInsetsListener(view) { v, windowInsets ->
            val cutoutInsets = windowInsets.getInsets(WindowInsetsCompat.Type.displayCutout())
            val systemBarInsets = windowInsets.getInsets(WindowInsetsCompat.Type.systemBars())

            // we cannot use applyInsetsToViewPadding() for this appBar, which collapses
            binding.appBar.setPadding(
                systemBarInsets.left,
                v.paddingTop,
                systemBarInsets.right,
                v.paddingBottom
            )

            binding.llContentContainer.setPadding(
                cutoutInsets.left + systemBarInsets.left,
                0,
                cutoutInsets.right + systemBarInsets.right,
                0
            )
            return@setOnApplyWindowInsetsListener windowInsets
        }
    }

    fun setCheckedChangeListener(binding: FragmentConfigureBinding) {
        binding.verboseLogs.setOnCheckedChangeListener { button, isChecked ->
            if (button.isPressed) {
                val dialog = BaseDialogFragment.createEnableVerboseLogsDialog(
                    isChecked,
                    object : BaseDialogFragment.OnCancelInterface {
                        override fun onCancel() {
                            binding.verboseLogs.setOnCheckedChangeListener(null)
                            binding.verboseLogs.isChecked = !isChecked
                            setCheckedChangeListener(binding)
                        }
                    }
                )
                dialog.show(parentFragmentManager, "ENABLE_VERBOSE_LOGS_DIALOG")
            }
        }
    }

    override fun onAppsClicked(v: View) {
        requireContext().navigateTo(Destination.AppRouting)
    }

    override fun onAppIconClicked(v: View) {
        requireContext().navigateTo(Destination.IconSetting)
    }

    override fun onAboutClicked(v: View) {
        requireContext().navigateTo(Destination.About)
    }

    override fun onPrivacyPolicyClicked(v: View) {
        findNavController().navigateSafe(R.id.action_configureFragment_to_PrivacyPolicy)
    }

    override fun onLicencesClicked(v: View) {
        findNavController().navigateSafe(R.id.action_configureFragment_to_Licenses)
    }

    override fun onTorLogsClicked(v: View) {
        findNavController().navigateSafe(R.id.action_configureFragment_to_LoggingFragment)
    }

    override fun onBridgeSettingsClicked(v: View) {
        findNavController().navigateSafe(R.id.action_configureFragment_to_bridgeSettingsFragment)
    }

    override fun onAlwaysOnClicked(v: View) {
        runCatching {
            startActivity(
                Intent(Settings.ACTION_VPN_SETTINGS).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK
                }
            )
        }.onFailure {
            // Stack traces can embed paths and environment details; log the type only.
            Log.w(TAG, "Unable to open VPN settings (${it.javaClass.simpleName})")
        }
    }

    override fun onExitLocationClicked(v: View) {
        requireContext().navigateTo(Destination.ExitSelection)
    }

    override fun onLeakCheckClicked(v: View) {
        val context = v.context
        val report = AndroidLeakVerificationProbe(context).collectDiagnosticReport()
        val gate = LeakVerificationGate().evaluate(
            evidence = report.evidence,
            nowElapsedRealtimeMillis = report.snapshot.observedAtElapsedRealtimeMillis
        )
        val snapshot = report.snapshot
        val lines = listOf(
            getString(R.string.leak_check_vpn_active, snapshot.vpnTransportActive),
            getString(R.string.leak_check_ipv4_route, snapshot.ipv4DefaultRoutePresent),
            getString(R.string.leak_check_ipv6_route, snapshot.ipv6DefaultRoutePresent),
            getString(R.string.leak_check_dns, snapshot.expectedTorDnsServersPresent),
            getString(R.string.leak_check_always_on, snapshot.alwaysOnLockdownSettingsConfigured),
            "",
            getString(
                R.string.leak_check_gate,
                if (gate.passed) "PASS" else "FAIL",
                gate.failures.joinToString(", ") { it.name }
            )
        )
        AlertDialog.Builder(context)
            .setTitle(R.string.leak_check_title)
            .setMessage(lines.joinToString("\n"))
            .setPositiveButton(android.R.string.ok, null)
            .show()
    }

    override fun onPanicClicked(v: View) {
        val context = v.context
        val options = arrayOf(
            getString(R.string.panic_also_delete_bridges),
            getString(R.string.panic_also_disable_recovery)
        )
        val selected = booleanArrayOf(false, false)
        AlertDialog.Builder(context)
            .setTitle(R.string.panic_title)
            .setMessage(R.string.panic_message)
            .setMultiChoiceItems(options, selected) { _, index, checked ->
                selected[index] = checked
            }
            .setPositiveButton(R.string.panic_confirm) { _, _ ->
                PanicAction.execute(
                    context,
                    PanicPlan(
                        clearSealedBridgeLines = selected[0],
                        disableAutoReconnect = selected[1]
                    )
                )
                Toast.makeText(context, R.string.panic_done, Toast.LENGTH_LONG).show()
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }

    override fun onOverlayLabClicked(v: View) {
        val context = v.context
        if (OverlayLabVpnService.isRunning()) {
            context.startService(
                Intent(context, OverlayLabVpnService::class.java)
                    .setAction(OverlayLabVpnService.ACTION_STOP)
            )
            return
        }
        if (VpnStatusObservable.isVPNActive()) {
            Toast.makeText(context, R.string.overlay_lab_stop_tor_first, Toast.LENGTH_LONG).show()
            return
        }
        val consent = VpnService.prepare(context)
        if (consent != null) {
            // The user must consent first; the next tap starts the lab.
            startActivity(consent)
            return
        }
        context.startService(
            Intent(context, OverlayLabVpnService::class.java)
                .setAction(OverlayLabVpnService.ACTION_START)
        )
    }
}
