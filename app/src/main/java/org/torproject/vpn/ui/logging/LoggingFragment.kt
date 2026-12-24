package org.torproject.vpn.ui.logging

import android.app.AlertDialog
import android.os.Build
import android.os.Bundle
import android.text.InputType
import android.view.View
import android.view.WindowManager
import android.widget.EditText
import android.widget.Toast
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.fragment.app.Fragment
import androidx.navigation.fragment.findNavController
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView.AdapterDataObserver
import com.google.android.material.snackbar.Snackbar
import org.torproject.onionmasq.logging.LogObservable
import org.torproject.vpn.BuildConfig
import org.torproject.vpn.R
import org.torproject.vpn.databinding.FragmentLoggingBinding
import org.torproject.vpn.features.DiagnosticsEnvelope
import org.torproject.vpn.features.DiagnosticsSummary
import org.torproject.vpn.features.FeaturePreferenceValues
import org.torproject.vpn.features.FeaturePreferences
import org.torproject.vpn.ui.logging.data.LoggingListAdapter
import org.torproject.vpn.utils.PreferenceHelper
import org.torproject.vpn.utils.SensitiveClipboard
import org.torproject.vpn.utils.applyInsetsToViewPadding
import org.torproject.vpn.utils.setStatusBarColor
import org.torproject.vpn.vpn.VpnStatusObservable

class LoggingFragment : Fragment(R.layout.fragment_logging) {

    private var logObservable = LogObservable.getInstance()

    override fun onStart() {
        super.onStart()
        // Keep session log content out of screenshots and the recent-apps preview while this
        // screen is visible. The flag is cleared when the fragment view is torn down.
        activity?.window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }

    override fun onDestroyView() {
        activity?.window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        super.onDestroyView()
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        val loggingListAdapter = LoggingListAdapter()
        val binding = FragmentLoggingBinding.bind(view)
        binding.rvLogList.adapter = loggingListAdapter
        binding.lifecycleOwner = viewLifecycleOwner
        binding.rvLogList.layoutManager =
            LinearLayoutManager(requireContext(), LinearLayoutManager.VERTICAL, false)
        logObservable.liveData.observe(viewLifecycleOwner) { _ ->
            loggingListAdapter.update(
                logObservable.logList
            )
        }

        val preferenceHelper = PreferenceHelper(view.context)
        logObservable.setVerboseLogs(preferenceHelper.verboseLogging)

        loggingListAdapter.registerAdapterDataObserver(object : AdapterDataObserver() {
            override fun onChanged() {
                binding.rvLogList.scrollToPosition(loggingListAdapter.itemCount.minus(1))
            }
        })

        ViewCompat.setOnApplyWindowInsetsListener(view) { _, windowInsets ->
            val insets = windowInsets.getInsets(WindowInsetsCompat.Type.systemBars())
            val cutoutInsets = windowInsets.getInsets(WindowInsetsCompat.Type.displayCutout())
            loggingListAdapter.setInsets(cutoutInsets, insets)
            return@setOnApplyWindowInsetsListener windowInsets
        }

        binding.toolbar.setNavigationOnClickListener {
            findNavController().popBackStack()
        }
        setStatusBarColor(binding.appBar)
        binding.toolbar.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                R.id.copy -> {
                    val logs = logObservable.getLogStrings(true)
                    // Mark the clip sensitive and clear it shortly after copying.
                    SensitiveClipboard.copy(requireContext(), getString(R.string.app_name), logs)
                    // Android 13+ has its own Toasts to confirm copy to clipboard
                    if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.S_V2) {
                        Snackbar.make(
                            binding.root,
                            getString(R.string.copied_clipboard),
                            Toast.LENGTH_SHORT
                        ).show()
                    }
                    return@setOnMenuItemClickListener true
                }
                R.id.copy_diagnostics -> {
                    SensitiveClipboard.copy(
                        requireContext(),
                        getString(R.string.app_name),
                        buildDiagnosticsSummary().toRedactedJson()
                    )
                    Snackbar.make(
                        binding.root,
                        getString(R.string.copied_clipboard),
                        Toast.LENGTH_SHORT
                    ).show()
                    return@setOnMenuItemClickListener true
                }
                R.id.copy_diagnostics_encrypted -> {
                    promptForEncryptedDiagnostics(binding.root)
                    return@setOnMenuItemClickListener true
                }
                else -> return@setOnMenuItemClickListener false
            }
        }
        applyInsetsToViewPadding(
            view = binding.appBar,
            left = true,
            top = true,
            right = true,
            bottom = false
        )
    }

    private fun buildDiagnosticsSummary(): DiagnosticsSummary {
        val preferences = PreferenceHelper(requireContext())
        val featurePreferences = FeaturePreferences(
            FeaturePreferenceValues(
                isolatePerApp = preferences.isolatePerApp,
                isolatePerRequest = preferences.isolatePerRequest,
                preferStealthTransports = preferences.preferStealthTransports
            )
        )
        val health = VpnStatusObservable.health.value
        return DiagnosticsSummary(
            appVersion = BuildConfig.VERSION_NAME,
            state = health.state,
            isolation = featurePreferences.isolationScope,
            profile = featurePreferences.stealthProfile,
            lastErrorClass = health.lastErrorClass
        )
    }

    private fun promptForEncryptedDiagnostics(rootView: View) {
        val input = EditText(requireContext()).apply {
            hint = getString(R.string.diagnostics_passphrase_hint)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        }
        AlertDialog.Builder(requireContext())
            .setTitle(R.string.diagnostics_passphrase_title)
            .setView(input)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                val passphrase = input.text?.toString().orEmpty()
                if (passphrase.isEmpty()) {
                    return@setPositiveButton
                }
                val sealed = DiagnosticsEnvelope.seal(
                    buildDiagnosticsSummary().toRedactedJson(),
                    passphrase.toCharArray()
                )
                SensitiveClipboard.copy(requireContext(), getString(R.string.app_name), sealed)
                Snackbar.make(
                    rootView,
                    getString(R.string.copied_clipboard),
                    Toast.LENGTH_SHORT
                ).show()
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }
}
