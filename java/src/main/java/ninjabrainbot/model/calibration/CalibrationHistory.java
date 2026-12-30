package ninjabrainbot.model.calibration;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

import ninjabrainbot.io.preferences.NinjabrainBotPreferences;
import ninjabrainbot.util.Logger;
import org.json.JSONArray;
import org.json.JSONException;

/**
 * Past calibrations, so that the player can go back if a new one turns out worse.
 */
public class CalibrationHistory {

	private static final int MAX_RECORDS = 100;

	private final File file;
	private final List<CalibrationRecord> records = new ArrayList<>();

	/**
	 * @param file can be null, to not save the history
	 */
	public CalibrationHistory(File file) {
		this.file = file;
		if (file != null && file.exists())
			load();
	}

	private void load() {
		try {
			JSONArray json = new JSONArray(new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8));
			for (int i = 0; i < json.length(); i++) {
				CalibrationRecord record = CalibrationRecord.fromJson(json.getJSONObject(i));
				if (record != null)
					records.add(record);
			}
		} catch (IOException | JSONException e) {
			Logger.log("Cannot read the calibration history", e);
		}
	}

	/**
	 * The oldest one first.
	 */
	public List<CalibrationRecord> getRecords() {
		return Collections.unmodifiableList(records);
	}

	/**
	 * Returns null if it has not been calibrated.
	 */
	public CalibrationRecord getLast(SigmaTarget target) {
		for (int i = records.size() - 1; i >= 0; i--) {
			if (records.get(i).target == target)
				return records.get(i);
		}
		return null;
	}

	void add(CalibrationRecord record) {
		records.add(record);
		if (records.size() > MAX_RECORDS)
			records.remove(0);
		if (file != null)
			save();
	}

	private void save() {
		JSONArray json = new JSONArray();
		records.forEach(record -> json.put(record.toJson()));
		File newFile = new File(file.getPath() + ".new");
		try {
			Files.createDirectories(file.getParentFile().toPath());
			Files.write(newFile.toPath(), json.toString(1).getBytes(StandardCharsets.UTF_8));
			Files.move(newFile.toPath(), file.toPath(), StandardCopyOption.REPLACE_EXISTING);
		} catch (IOException e) {
			Logger.log("Cannot save the calibration history", e);
		}
	}

	/**
	 * Goes back to the settings from before the given calibration.
	 */
	public void restore(CalibrationRecord record, NinjabrainBotPreferences preferences) {
		record.target.preference(preferences).set((float) record.previousSigma);
		if (record.previousCrosshairCorrection != null)
			preferences.crosshairCorrection.set(record.previousCrosshairCorrection);
	}

}
